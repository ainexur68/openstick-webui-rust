//! `GET /api/terminal`: WebSocket bridge to a login PTY (terminal.go).
//!
//! Protocol (unchanged): the server sends the PTY output as binary frames;
//! the browser sends text frames with JSON `{"type":"input","data":"..."}`,
//! `{"type":"resize","cols":N,"rows":N}` (or anything else, ignored, for
//! heartbeats). Session, CSRF and Origin checks run before the upgrade.

use crate::app::App;
use crate::exec::PATH_ENV;
use crate::http::{fail, set_header, text_status, Resp, Rq};
use crate::linux_auth::valid_linux_username;
use futures_util::{SinkExt, StreamExt};
use hyper::{Response, StatusCode};
use serde::Deserialize;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::process::CommandExt;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::unix::AsyncFd;
use tokio_tungstenite::tungstenite::protocol::{Message, Role, WebSocketConfig};
use tokio_tungstenite::WebSocketStream;

/// Description of the process behind a terminal (program, arguments without
/// argv[0], working directory and the complete environment).
#[derive(Debug, Clone, PartialEq)]
pub struct TerminalCommand {
    pub program: String,
    pub args: Vec<String>,
    pub dir: String,
    pub env: Vec<String>,
}

pub fn terminal_command(username: &str) -> Result<TerminalCommand, String> {
    if !valid_linux_username(username) {
        return Err("invalid terminal account".into());
    }
    // runuser's login mode uses the account's shell, home, UID/GID and supplementary
    // groups through Debian's PAM stack. Never fall back to the service's root shell.
    Ok(TerminalCommand {
        program: "/usr/sbin/runuser".into(),
        args: vec!["--login".into(), "--".into(), username.into()],
        dir: "/".into(),
        // Do not pass service credentials or root's environment to the user's shell.
        env: vec!["TERM=xterm-256color".into(), "COLORTERM=truecolor".into(), format!("PATH={PATH_ENV}")],
    })
}

pub struct Pty {
    pub master: OwnedFd,
    slave: OwnedFd,
}

pub fn open_pty() -> std::io::Result<Pty> {
    // SAFETY: standard pty setup; every descriptor is checked and owned immediately.
    unsafe {
        let m = libc::posix_openpt(libc::O_RDWR | libc::O_NOCTTY | libc::O_CLOEXEC);
        if m < 0 {
            return Err(std::io::Error::last_os_error());
        }
        let master = OwnedFd::from_raw_fd(m);
        if libc::grantpt(m) != 0 || libc::unlockpt(m) != 0 {
            return Err(std::io::Error::last_os_error());
        }
        let mut name = [0 as libc::c_char; 128];
        if libc::ptsname_r(m, name.as_mut_ptr(), name.len()) != 0 {
            return Err(std::io::Error::last_os_error());
        }
        let s = libc::open(name.as_ptr(), libc::O_RDWR | libc::O_NOCTTY | libc::O_CLOEXEC);
        if s < 0 {
            return Err(std::io::Error::last_os_error());
        }
        let fl = libc::fcntl(m, libc::F_GETFL);
        libc::fcntl(m, libc::F_SETFL, fl | libc::O_NONBLOCK);
        Ok(Pty { master, slave: OwnedFd::from_raw_fd(s) })
    }
}

pub fn set_winsize(fd: RawFd, cols: u16, rows: u16) {
    let ws = libc::winsize { ws_row: rows, ws_col: cols, ws_xpixel: 0, ws_ypixel: 0 };
    // SAFETY: TIOCSWINSZ with a valid winsize on an owned descriptor.
    unsafe {
        libc::ioctl(fd, libc::TIOCSWINSZ, &ws);
    }
}

/// Starts the command on a fresh PTY as session leader with the PTY as controlling terminal.
pub fn start(cmd: &TerminalCommand) -> std::io::Result<(tokio::process::Child, AsyncFd<OwnedFd>)> {
    let pty = open_pty()?;
    let mut command = std::process::Command::new(&cmd.program);
    command.args(&cmd.args).current_dir(&cmd.dir).env_clear();
    for kv in &cmd.env {
        if let Some((k, v)) = kv.split_once('=') {
            command.env(k, v);
        }
    }
    command.stdin(Stdio::from(pty.slave.try_clone()?)).stdout(Stdio::from(pty.slave.try_clone()?)).stderr(Stdio::from(pty.slave));
    // SAFETY: only async-signal-safe calls (setsid, ioctl) between fork and exec.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() < 0 {
                return Err(std::io::Error::last_os_error());
            }
            if libc::ioctl(0, libc::TIOCSCTTY as _, 0) < 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let child = tokio::process::Command::from(command).spawn()?;
    // SAFETY: the descriptor is an owned, non-blocking pty master that AsyncFd now owns.
    let master = unsafe { AsyncFd::register(pty.master)? };
    Ok((child, master))
}

async fn read_master(master: &AsyncFd<OwnedFd>, buf: &mut [u8]) -> std::io::Result<usize> {
    loop {
        let mut guard = master.readable().await?;
        match guard.try_io(|fd| {
            // SAFETY: reading into a valid buffer from an owned descriptor.
            let n = unsafe { libc::read(fd.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) };
            if n < 0 {
                Err(std::io::Error::last_os_error())
            } else {
                Ok(n as usize)
            }
        }) {
            Ok(r) => return r,
            Err(_would_block) => continue,
        }
    }
}

async fn write_master(master: &AsyncFd<OwnedFd>, mut data: &[u8]) -> std::io::Result<()> {
    while !data.is_empty() {
        let mut guard = master.writable().await?;
        match guard.try_io(|fd| {
            // SAFETY: writing from a valid buffer to an owned descriptor.
            let n = unsafe { libc::write(fd.as_raw_fd(), data.as_ptr().cast(), data.len()) };
            if n < 0 {
                Err(std::io::Error::last_os_error())
            } else {
                Ok(n as usize)
            }
        }) {
            Ok(Ok(n)) => data = &data[n..],
            Ok(Err(e)) => return Err(e),
            Err(_would_block) => continue,
        }
    }
    Ok(())
}

#[derive(Deserialize, Default)]
struct ClientMessage {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    data: String,
    #[serde(default)]
    cols: u16,
    #[serde(default)]
    rows: u16,
}

/// Builds the 101 response for a valid WebSocket handshake request.
fn handshake_response(rq: &Rq) -> Result<Resp, Resp> {
    let has = |name: &str, token: &str| rq.header(name).split(',').any(|t| t.trim().eq_ignore_ascii_case(token));
    if !has("connection", "upgrade") || !has("upgrade", "websocket") {
        return Err(text_status(400, "Bad Request: 'upgrade' token not found in 'Connection' header\n"));
    }
    if rq.header("sec-websocket-version") != "13" {
        return Err(text_status(400, "Bad Request: unsupported version: 13 not found in 'Sec-Websocket-Version' list\n"));
    }
    let key = rq.header("sec-websocket-key");
    if key.is_empty() {
        return Err(text_status(400, "Bad Request: 'Sec-WebSocket-Key' header is missing or blank\n"));
    }
    let mut resp = Response::new(crate::http::empty());
    *resp.status_mut() = StatusCode::SWITCHING_PROTOCOLS;
    set_header(&mut resp, "upgrade", "websocket");
    set_header(&mut resp, "connection", "Upgrade");
    set_header(&mut resp, "sec-websocket-accept", &tokio_tungstenite::tungstenite::handshake::derive_accept_key(key.as_bytes()));
    Ok(resp)
}

pub async fn terminal(app: &Arc<App>, rq: Rq) -> Resp {
    let Some(session) = rq.session.clone() else {
        return fail(401, "Sign in to continue");
    };
    #[cfg(test)]
    let overridden = app.terminal_override.lock().unwrap().clone();
    #[cfg(not(test))]
    let overridden: Option<TerminalCommand> = None;
    let command = match overridden.map(Ok).unwrap_or_else(|| terminal_command(&session.username)) {
        Ok(c) => c,
        Err(_) => return fail(403, "Invalid terminal account"),
    };
    upgrade(app, rq, command).await
}

/// Upgrades the connection and bridges it to `command`.
pub async fn upgrade(app: &Arc<App>, mut rq: Rq, command: TerminalCommand) -> Resp {
    let resp = match handshake_response(&rq) {
        Ok(r) => r,
        Err(r) => return r,
    };
    let Some(on_upgrade) = rq.on_upgrade.take() else {
        return text_status(500, "upgrade unsupported\n");
    };
    let session = rq.session.clone().unwrap_or_default();
    let token = rq.cookie("openstick_session").unwrap_or_default();
    let app = app.clone();
    tokio::spawn(async move {
        let Ok(upgraded) = on_upgrade.await else { return };
        let config = WebSocketConfig::default().max_message_size(Some(64 << 10)).max_frame_size(Some(64 << 10));
        let ws = WebSocketStream::from_raw_socket(hyper_util::rt::TokioIo::new(upgraded), Role::Server, Some(config)).await;
        bridge(app, ws, command, session.username, token).await;
    });
    resp
}

async fn bridge<S>(app: Arc<App>, mut ws: WebSocketStream<S>, command: TerminalCommand, username: String, token: String)
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    let (mut child, master) = match start(&command) {
        Ok(v) => v,
        Err(e) => {
            let _ = ws.send(Message::text(e.to_string())).await;
            return;
        }
    };
    let pid = child.id().map(|p| p as i32);
    app.audit("terminal.open", &format!("login PTY user={username}"), true);
    let mut buf = vec![0u8; 8192];
    loop {
        tokio::select! {
            read = read_master(&master, &mut buf) => {
                match read {
                    Ok(n) if n > 0 => {
                        let sent = tokio::time::timeout(Duration::from_secs(10), ws.send(Message::binary(buf[..n].to_vec()))).await;
                        if !matches!(sent, Ok(Ok(()))) { break; }
                    }
                    _ => { let _ = ws.close(None).await; break; }
                }
            }
            msg = ws.next() => {
                let data = match msg {
                    Some(Ok(Message::Text(t))) => t.as_bytes().to_vec(),
                    Some(Ok(Message::Binary(b))) => b.to_vec(),
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                    Some(Ok(_)) => continue,
                };
                // Expired/logged-out sessions cannot keep an existing shell open.
                if app.session_for_token(&token).is_none() { break; }
                let Ok(message) = serde_json::from_slice::<ClientMessage>(&data) else { continue };
                match message.kind.as_str() {
                    "input" => { let _ = write_master(&master, message.data.as_bytes()).await; }
                    "resize" if (10..=500).contains(&message.cols) && (2..=200).contains(&message.rows) => {
                        set_winsize(master.as_raw_fd(), message.cols, message.rows);
                    }
                    _ => {}
                }
            }
        }
    }
    drop(master);
    if let Some(p) = pid {
        // SAFETY: signalling the shell's own session/process group.
        unsafe { libc::kill(-p, libc::SIGHUP) };
    }
    if tokio::time::timeout(Duration::from_secs(2), child.wait()).await.is_err() {
        if let Some(p) = pid {
            // SAFETY: as above.
            unsafe { libc::kill(-p, libc::SIGKILL) };
        }
        let _ = child.wait().await;
    }
    app.audit("terminal.close", &format!("login PTY user={username}"), true);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_uses_login_account() {
        for username in ["user", "other-admin", "root"] {
            let c = terminal_command(username).unwrap();
            assert_eq!(c.program, "/usr/sbin/runuser");
            assert_eq!(c.args, vec!["--login", "--", username], "terminal must switch to the session account");
            assert_eq!(c.dir, "/", "terminal starts in privileged service directory");
            assert_eq!(c.env, vec!["TERM=xterm-256color", "COLORTERM=truecolor", "PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin"], "terminal inherited service environment");
        }
    }

    #[test]
    fn rejects_invalid_accounts() {
        for username in ["", "-root", "../root", "user;id", "user\nroot", "user root"] {
            assert!(terminal_command(username).is_err(), "invalid terminal account accepted: {username:?}");
        }
    }

    #[tokio::test]
    async fn requires_session_before_upgrade() {
        let app = crate::test_support::test_app();
        let resp = terminal(&app, Rq::test("GET", "/api/terminal", b"")).await;
        assert_eq!(resp.status().as_u16(), 401);
    }

    #[tokio::test]
    async fn websocket_security() {
        let app = crate::test_support::test_app();
        let (cookie, csrf) = crate::test_support::login(&app).await;
        // (name, token, origin, authenticated, expected status)
        let cases = [("no session", csrf.as_str(), "", false, 401), ("missing CSRF", "", "", true, 403), ("wrong CSRF", "wrong", "", true, 403), ("cross origin", csrf.as_str(), "https://evil.example", true, 403)];
        for (name, token, origin, authenticated, status) in cases {
            let mut rq = Rq::test("GET", &format!("/api/terminal?csrf={token}"), b"");
            if !origin.is_empty() {
                rq.set_header("origin", origin);
            }
            if authenticated {
                rq.set_header("cookie", &cookie);
            }
            let resp = crate::http::handle_request(&app, rq).await;
            assert_eq!(resp.status().as_u16(), status, "{name}");
        }
    }

    /// Full protocol exercise over a real socket with an unprivileged shell
    /// (the production command needs root for runuser).
    #[tokio::test]
    async fn pty_bridge_over_websocket() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let app = crate::test_support::test_app();
        let (cookie, csrf) = crate::test_support::login(&app).await;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        *app.terminal_override.lock().unwrap() = Some(TerminalCommand { program: "/bin/sh".into(), args: vec![], dir: "/".into(), env: vec!["TERM=xterm-256color".into(), "PS1=".into(), "PATH=/usr/bin:/bin".into()] });
        let (_tx, rx) = tokio::sync::watch::channel(false);
        let server_app = app.clone();
        tokio::spawn(async move {
            let (tcp, peer) = listener.accept().await.unwrap();
            crate::http::serve_connection(tcp, crate::http::Handler::App(server_app), peer, false, rx).await;
        });
        let mut tcp = tokio::net::TcpStream::connect(addr).await.unwrap();
        let request = format!("GET /api/terminal?csrf={csrf} HTTP/1.1\r\nHost: {addr}\r\nCookie: {cookie}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n");
        tcp.write_all(request.as_bytes()).await.unwrap();
        let mut head = Vec::new();
        let mut byte = [0u8; 1];
        while !head.ends_with(b"\r\n\r\n") {
            tcp.read_exact(&mut byte).await.unwrap();
            head.push(byte[0]);
        }
        let head = String::from_utf8_lossy(&head).to_lowercase();
        assert!(head.starts_with("http/1.1 101"), "{head}");
        assert!(head.contains("sec-websocket-accept: s3pplmbitxaq9kygzzhzrbk+xoo="), "{head}");
        let mut ws = WebSocketStream::from_raw_socket(tcp, Role::Client, None).await;
        let resize = serde_json::json!({"type": "resize", "cols": 101, "rows": 33}).to_string();
        ws.send(Message::text(resize)).await.unwrap();
        let input = serde_json::json!({"type": "input", "data": "stty size; echo WEBUI_$((40+2))_END\r"}).to_string();
        ws.send(Message::text(input)).await.unwrap();
        let mut output = String::new();
        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
        while !output.contains("WEBUI_42_END\r\n") {
            let next = tokio::time::timeout_at(deadline, ws.next()).await.expect("terminal output timed out");
            match next {
                Some(Ok(Message::Binary(b))) => output.push_str(&String::from_utf8_lossy(&b)),
                other => panic!("unexpected websocket event: {other:?} after {output:?}"),
            }
        }
        assert!(output.contains("33 101"), "resize not applied: {output:?}");
    }

    #[tokio::test]
    async fn missing_account_fails_closed() {
        // SAFETY: geteuid has no preconditions.
        if unsafe { libc::geteuid() } != 0 {
            return; // requires root for runuser
        }
        let command = terminal_command("webui_no_such_account").unwrap();
        let (mut child, _master) = start(&command).unwrap();
        let status = child.wait().await.unwrap();
        assert!(!status.success(), "missing account unexpectedly opened a shell");
    }

    /// Opt in on the device as root with OPENSTICK_TERMINAL_TEST_USER=user. No account
    /// or system configuration is changed; only a real login PTY is opened and closed.
    #[tokio::test]
    async fn login_identity() {
        // SAFETY: geteuid has no preconditions.
        let root = unsafe { libc::geteuid() } == 0;
        let Ok(username) = std::env::var("OPENSTICK_TERMINAL_TEST_USER") else { return };
        if !root || username.is_empty() {
            return;
        }
        std::env::set_var("OPENSTICK_TERMINAL_TEST_SECRET", "must-not-reach-the-shell");
        let command = terminal_command(&username).unwrap();
        let (mut child, master) = start(&command).unwrap();
        set_winsize(master.as_raw_fd(), 101, 33);
        write_master(&master, b"printf 'WEBUI_%s\\n' START; id -un; id -u; printf '%s\\n' \"$HOME\" \"$PWD\" \"$USER\" \"$TERM\" \"${OPENSTICK_TERMINAL_TEST_SECRET-unset}\"; stty size; printf 'WEBUI_%s\\n' END\r").await.unwrap();
        let mut output = String::new();
        let mut buf = vec![0u8; 4096];
        let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
        while !output.contains("WEBUI_END\r\n") {
            let n = tokio::time::timeout_at(deadline, read_master(&master, &mut buf)).await.expect("timed out").unwrap();
            output.push_str(&String::from_utf8_lossy(&buf[..n]));
        }
        let output = output.replace('\r', "");
        let identity = output.split("WEBUI_START\n").nth(1).unwrap().split("WEBUI_END").next().unwrap();
        let lines: Vec<&str> = identity.trim().split('\n').collect();
        assert_eq!(lines[0], username);
        assert_ne!(lines[1], "0", "terminal kept root privileges");
        assert_eq!(lines[5], "xterm-256color");
        assert_eq!(lines[6], "unset", "service environment leaked into the shell");
        assert_eq!(lines[7], "33 101");
        // SAFETY: signalling the shell's own process group.
        unsafe { libc::kill(-(child.id().unwrap() as i32), libc::SIGHUP) };
        let _ = child.wait().await;
    }
}
