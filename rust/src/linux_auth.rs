//! Debian password check through the stick's own sshd (linux_auth.go).
//!
//! The connection is loopback only and the server host key must equal one of
//! `/etc/ssh/ssh_host_*_key.pub`. No session or command is opened and the
//! password is not kept after this call.

use crate::app::AuthError;
use crate::exec::{output, run};
use crate::util::glob;
use base64::Engine;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpStream;

pub fn valid_linux_username(name: &str) -> bool {
    crate::util::shape(name, 1, 32, |c| c.is_ascii_lowercase() || c == b'_', |c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-')
}

/// Wire blobs of every local host public key.
fn host_key_blobs() -> Vec<Vec<u8>> {
    let mut keys = Vec::new();
    for path in glob("/etc/ssh/ssh_host_*_key.pub") {
        let Ok(data) = std::fs::read_to_string(&path) else { continue };
        let mut parts = data.split_whitespace();
        let (Some(_kind), Some(b64)) = (parts.next(), parts.next()) else { continue };
        if let Ok(blob) = base64::engine::general_purpose::STANDARD.decode(b64) {
            keys.push(blob);
        }
    }
    keys
}

struct Pinned {
    keys: Vec<Vec<u8>>,
}

impl russh::client::Handler for Pinned {
    type Error = russh::Error;

    async fn check_server_key(&mut self, key: &russh::keys::PublicKeyOrCertificate) -> Result<bool, Self::Error> {
        let russh::keys::PublicKeyOrCertificate::PublicKey { key, .. } = key else { return Ok(false) };
        let Ok(received) = key.to_bytes() else { return Ok(false) };
        Ok(self.keys.contains(&received))
    }
}

/// SSH password login over `stream`, accepting only the pinned host keys. No
/// channel is opened. Every failure (handshake, key mismatch, wrong password) is `false`.
async fn password_login(stream: TcpStream, keys: Vec<Vec<u8>>, username: &str, password: &str) -> bool {
    let config = Arc::new(russh::client::Config { inactivity_timeout: Some(Duration::from_secs(20)), ..Default::default() });
    let (user, pass) = (username.to_string(), password.to_string());
    let attempt = async {
        let mut session = russh::client::connect_stream(config, stream, Pinned { keys }).await.map_err(|_| ())?;
        let result = session.authenticate_password(user, pass).await.map_err(|_| ())?;
        let _ = session.disconnect(russh::Disconnect::ByApplication, "", "en").await;
        Ok::<bool, ()>(result.success())
    };
    matches!(tokio::time::timeout(Duration::from_secs(20), attempt).await, Ok(Ok(true)))
}

pub async fn authenticate_debian(username: &str, password: &str) -> Result<(), AuthError> {
    if !valid_linux_username(username) || password.is_empty() || password.len() > 512 {
        return Err(AuthError::Rejected("invalid credentials".into()));
    }
    let keys = host_key_blobs();
    if keys.is_empty() {
        return Err(AuthError::Unavailable("no local SSH host public keys".into()));
    }
    let stream = match tokio::time::timeout(Duration::from_secs(5), TcpStream::connect("127.0.0.1:22")).await {
        Ok(Ok(s)) => s,
        Ok(Err(e)) => {
            crate::logf!("Debian auth connection: {e}");
            return Err(AuthError::Unavailable("cannot reach local sshd".into()));
        }
        Err(_) => {
            crate::logf!("Debian auth connection: timeout");
            return Err(AuthError::Unavailable("cannot reach local sshd".into()));
        }
    };
    if !password_login(stream, keys, username, password).await {
        return Err(AuthError::Rejected("Debian SSH/PAM authentication rejected".into()));
    }
    // A successful system login is not enough: management APIs run as root even
    // though the terminal uses the signed-in account, so keep the admin gate.
    if output("id", &["-u", username]).await == "0" {
        return Ok(());
    }
    if run("sudo", &["-n", "-l", "-U", username, "--", "/bin/sh"]).await.1.is_err() {
        return Err(AuthError::Rejected("account is not authorized for a root shell".into()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use russh::server::{Auth, Config, Handler, Msg};
    use tokio::net::TcpListener;

    const HOST_KEY: &str = "-----BEGIN OPENSSH PRIVATE KEY-----
b3BlbnNzaC1rZXktdjEAAAAABG5vbmUAAAAEbm9uZQAAAAAAAAABAAAAMwAAAAtzc2gtZW
QyNTUxOQAAACB+XGWL0AHUv2Ve1KvXKcYTMF2ubzHJN2d8fPHQRYYpQgAAAIgLDZ8XCw2f
FwAAAAtzc2gtZWQyNTUxOQAAACB+XGWL0AHUv2Ve1KvXKcYTMF2ubzHJN2d8fPHQRYYpQg
AAAED3o7wU7WoRbGJ+OTmm2lT1z4mUNGOgwFdOsu8tb0E+UH5cZYvQAdS/ZV7Uq9cpxhMw
Xa5vMck3Z3x88dBFhilCAAAABHRlc3QB
-----END OPENSSH PRIVATE KEY-----
";
    /// Public halves of HOST_KEY and an unrelated key, as in /etc/ssh/ssh_host_*_key.pub.
    const HOST_PUB: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIH5cZYvQAdS/ZV7Uq9cpxhMwXa5vMck3Z3x88dBFhilC test";
    const OTHER_PUB: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAII+97WLT/+YBkvx1BlkyVDiKsAyZ4FsfjkUJ7cCxGoXZ test";

    struct Server;
    impl Handler for Server {
        type Error = russh::Error;
        async fn auth_password(&mut self, user: &str, password: &str) -> Result<Auth, Self::Error> {
            Ok(if user == "user" && password == "right" { Auth::Accept } else { Auth::reject() })
        }
        async fn channel_open_session(&mut self, _: russh::Channel<Msg>, reply: russh::server::ChannelOpenHandle, _: &mut russh::server::Session) -> Result<(), Self::Error> {
            reply.accept().await;
            Ok(())
        }
    }

    fn blob(public: &str) -> Vec<u8> {
        base64::engine::general_purpose::STANDARD.decode(public.split_whitespace().nth(1).unwrap()).unwrap()
    }

    async fn login_to_test_server(pinned: &str, user: &str, password: &str) -> bool {
        let mut config = Config { auth_rejection_time: Duration::from_millis(10), auth_rejection_time_initial: Some(Duration::ZERO), ..Default::default() };
        config.keys.push(russh::keys::PrivateKey::from_openssh(HOST_KEY).unwrap());
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (socket, _) = listener.accept().await.unwrap();
            if let Ok(running) = russh::server::run_stream(Arc::new(config), socket, Server).await {
                let _ = running.await;
            }
        });
        let stream = TcpStream::connect(addr).await.unwrap();
        let ok = password_login(stream, vec![blob(pinned)], user, password).await;
        server.abort();
        ok
    }

    #[tokio::test]
    async fn ssh_password_login_with_pinned_host_key() {
        assert!(login_to_test_server(HOST_PUB, "user", "right").await, "valid credentials rejected");
        assert!(!login_to_test_server(HOST_PUB, "user", "wrong").await, "wrong password accepted");
        assert!(!login_to_test_server(HOST_PUB, "nobody", "right").await, "unknown account accepted");
        assert!(!login_to_test_server(OTHER_PUB, "user", "right").await, "login succeeded against an unpinned host key");
    }

    #[test]
    fn host_key_files_are_read_as_blobs() {
        assert_eq!(blob(HOST_PUB).len(), 51);
    }

    #[test]
    fn username_pattern() {
        for ok in ["user", "_svc", "a-b_c9"] {
            assert!(valid_linux_username(ok), "{ok}");
        }
        for bad in ["", "-root", "../root", "user;id", "user\nroot", "user root", "UPPER", &"u".repeat(33)] {
            assert!(!valid_linux_username(bad), "{bad:?}");
        }
    }
}
