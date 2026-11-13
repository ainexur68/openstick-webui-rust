//! OpenStick Console backend: a web admin console for OpenStick 4G USB sticks.

// Handlers return `Result<_, Resp>` where the error is the finished HTTP response.
#![allow(clippy::result_large_err)]

mod actions;
mod app;
mod auth;
mod backup;
mod exec;
mod files;
mod hardware;
mod hotspot;
mod http;
mod linux_auth;
mod listener;
mod modem_actions;
mod modem_view;
mod monitor;
mod network_actions;
mod openconnect;
mod routes;
mod speedtest;
mod system_actions;
mod terminal;
mod tls;
mod ttl;
mod users;
mod util;
mod v2raya;
mod vpn_firewall;
mod wifi_persistence;

#[cfg(test)]
mod api_tests;
#[cfg(test)]
mod test_support;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;

struct Options {
    listen: String,
    http_listen: String,
    bind_interface: String,
    state: String,
    tls_cert: String,
    tls_key: String,
}

fn usage() -> String {
    "Usage of openstick-webui:\n  -bind-interface string\n    \tLinux interface for management listeners only (for example br0)\n  -http-listen string\n    \tHTTP redirect listen address (empty to disable) (default \":80\")\n  -listen string\n    \tHTTPS listen address (default \":443\")\n  -state string\n    \tPrivate state directory (default \"/var/lib/openstick-webui\")\n  -tls-cert string\n    \tPEM certificate (default: persistent self-signed certificate)\n  -tls-key string\n    \tPEM private key (required with --tls-cert)\n".into()
}

/// Go `flag` package syntax: `-name value`, `--name value`, `-name=value`.
fn parse_flags(args: &[String]) -> Result<Options, String> {
    let mut o = Options { listen: ":443".into(), http_listen: ":80".into(), bind_interface: String::new(), state: "/var/lib/openstick-webui".into(), tls_cert: String::new(), tls_key: String::new() };
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        i += 1;
        if !arg.starts_with('-') || arg == "-" || arg == "--" {
            if arg == "--" {
                break;
            }
            break; // first non-flag argument ends flag parsing, as in Go
        }
        let name = arg.trim_start_matches('-');
        let (name, inline) = match name.split_once('=') {
            Some((n, v)) => (n, Some(v.to_string())),
            None => (name, None),
        };
        if name == "h" || name == "help" {
            return Err("help".into());
        }
        let known = ["listen", "http-listen", "bind-interface", "state", "tls-cert", "tls-key"];
        if !known.contains(&name) {
            return Err(format!("flag provided but not defined: -{name}"));
        }
        let value = match inline {
            Some(v) => v,
            None => {
                if i >= args.len() {
                    return Err(format!("flag needs an argument: -{name}"));
                }
                i += 1;
                args[i - 1].clone()
            }
        };
        match name {
            "listen" => o.listen = value,
            "http-listen" => o.http_listen = value,
            "bind-interface" => o.bind_interface = value,
            "state" => o.state = value,
            "tls-cert" => o.tls_cert = value,
            _ => o.tls_key = value,
        }
    }
    Ok(o)
}

fn fatal(msg: &str) -> ! {
    logf!("{msg}");
    std::process::exit(1);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("v2raya-net") {
        std::process::exit(v2raya::net(&args[2..]));
    }
    let options = match parse_flags(&args[1..]) {
        Ok(o) => o,
        Err(e) if e == "help" => {
            eprint!("{}", usage());
            std::process::exit(0);
        }
        Err(e) => {
            eprintln!("{e}");
            eprint!("{}", usage());
            std::process::exit(2);
        }
    };
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap_or_else(|e| fatal(&e.to_string()));
    runtime.block_on(run(options));
}

async fn run(o: Options) {
    {
        use std::os::unix::fs::DirBuilderExt;
        if let Err(e) = std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&o.state) {
            fatal(&e.to_string());
        }
    }
    let (cert, key) = tls::prepare_tls(std::path::Path::new(&o.state), &o.tls_cert, &o.tls_key).unwrap_or_else(|e| fatal(&e));
    let tls_config = tls::server_config(&cert, &key).unwrap_or_else(|e| fatal(&e));
    let redirect = Arc::new(http::https_redirect(&o.listen).unwrap_or_else(|e| fatal(&e)));
    let application = app::App::new(&o.state);
    let listener = listener::management_listener(&o.listen, &o.bind_interface).unwrap_or_else(|e| fatal(&format!("listen tcp {}: {}", o.listen, util::os_msg(&e))));
    let http_listener = if o.http_listen.is_empty() {
        None
    } else {
        Some(listener::management_listener(&o.http_listen, &o.bind_interface).unwrap_or_else(|e| fatal(&format!("listen tcp {}: {}", o.http_listen, util::os_msg(&e)))))
    };
    system_actions::restore_firewall(&application).await;
    ttl::restore_ttl(&application).await;

    let (stop_tx, stop_rx) = watch::channel(false);
    let active = Arc::new(AtomicUsize::new(0));
    tokio::spawn(monitor::monitor(application.clone(), stop_rx.clone()));

    let acceptor = tokio_rustls::TlsAcceptor::from(tls_config);
    tokio::spawn(accept_loop(listener, stop_rx.clone(), active.clone(), {
        let app = application.clone();
        move |tcp, peer, shutdown, guard| {
            let (acceptor, app) = (acceptor.clone(), app.clone());
            async move {
                let _guard = guard;
                if let Ok(Ok(tls)) = tokio::time::timeout(Duration::from_secs(10), acceptor.accept(tcp)).await {
                    http::serve_connection(tls, http::Handler::App(app), peer, true, shutdown).await;
                }
            }
        }
    }));
    if let Some(l) = http_listener {
        logf!("HTTP {} redirects to HTTPS", o.http_listen);
        tokio::spawn(accept_loop(l, stop_rx.clone(), active.clone(), move |tcp, peer, shutdown, guard| {
            let redirect = redirect.clone();
            async move {
                let _guard = guard;
                http::serve_connection(tcp, http::Handler::Redirect(redirect), peer, false, shutdown).await;
            }
        }));
    }
    logf!("OpenStick Console {} listening on HTTPS {}", app::VERSION, o.listen);

    let mut sigterm = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).unwrap_or_else(|e| fatal(&e.to_string()));
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = sigterm.recv() => {}
    }
    let _ = stop_tx.send(true);
    application.stop_jobs();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(8);
    while active.load(Ordering::Relaxed) > 0 && tokio::time::Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// Decrements the connection counter when a connection task ends.
struct ConnGuard(Arc<AtomicUsize>);
impl Drop for ConnGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

async fn accept_loop<F, Fut>(listener: tokio::net::TcpListener, mut stop: watch::Receiver<bool>, active: Arc<AtomicUsize>, handler: F)
where
    F: Fn(tokio::net::TcpStream, std::net::SocketAddr, watch::Receiver<bool>, ConnGuard) -> Fut,
    Fut: std::future::Future<Output = ()> + Send + 'static,
{
    loop {
        tokio::select! {
            _ = stop.changed() => return,
            accepted = listener.accept() => match accepted {
                Ok((tcp, peer)) => {
                    let _ = tcp.set_nodelay(true);
                    active.fetch_add(1, Ordering::Relaxed);
                    tokio::spawn(handler(tcp, peer, stop.clone(), ConnGuard(active.clone())));
                }
                Err(e) => {
                    logf!("accept: {e}");
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn flags_follow_go_syntax() {
        let o = parse_flags(&s(&["--listen", ":443", "--http-listen", ":80", "--state", "/var/lib/openstick-webui"])).unwrap();
        assert_eq!((o.listen.as_str(), o.http_listen.as_str(), o.state.as_str()), (":443", ":80", "/var/lib/openstick-webui"));
        let o = parse_flags(&s(&["-listen=:8443", "-http-listen=", "-bind-interface", "br0"])).unwrap();
        assert!(o.listen == ":8443" && o.http_listen.is_empty() && o.bind_interface == "br0");
        assert!(parse_flags(&s(&["--nope", "x"])).is_err());
        assert!(parse_flags(&s(&["--listen"])).is_err());
        let d = parse_flags(&[]).unwrap();
        assert_eq!((d.listen.as_str(), d.http_listen.as_str(), d.state.as_str()), (":443", ":80", "/var/lib/openstick-webui"));
    }
}
