//! Minimal HTTP/1.1 GET client for subscriptions and geodata (the Go
//! `http.Client` of `v2rayaHTTPClient`), plus the marked TCP dial used by the
//! latency test. Direct connections carry SO_MARK 255; the proxied variant goes
//! through the core's loopback SOCKS5 inbound.

use super::config::SOCKS_PORT;
use crate::exec::Cancel;
use bytes::Bytes;
use http_body_util::{BodyExt, Empty};
use std::io::{self, Read};
use std::net::SocketAddr;
use std::os::fd::AsRawFd;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpSocket, TcpStream};

pub trait Io: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Io for T {}

#[derive(Clone, Copy)]
pub struct Client {
    pub via_proxy: bool,
    pub timeout: Duration,
}

impl Client {
    /// `v2rayaHTTPClient(viaProxy)`: 40 second overall timeout.
    pub fn new(via_proxy: bool) -> Client {
        Client { via_proxy, timeout: Duration::from_secs(40) }
    }
}

/// TCP connect with SO_MARK, trying every resolved address in turn.
pub async fn dial_marked(host: &str, port: u16, timeout: Duration) -> io::Result<TcpStream> {
    let attempt = async {
        let addrs: Vec<SocketAddr> = tokio::net::lookup_host((host, port)).await?.collect();
        let mut last = io::Error::new(io::ErrorKind::NotFound, format!("lookup {host}: no such host"));
        for addr in addrs {
            let socket = if addr.is_ipv4() { TcpSocket::new_v4()? } else { TcpSocket::new_v6()? };
            super::mark::set_mark(socket.as_raw_fd())?;
            match socket.connect(addr).await {
                Ok(s) => return Ok(s),
                Err(e) => last = e,
            }
        }
        Err(last)
    };
    match tokio::time::timeout(timeout, attempt).await {
        Ok(r) => r,
        Err(_) => Err(io::Error::new(io::ErrorKind::TimedOut, "i/o timeout")),
    }
}

struct Url {
    https: bool,
    host: String,
    port: u16,
    path: String,
    auth: Option<String>,
}

fn parse_url(raw: &str) -> Result<Url, String> {
    let (scheme, rest) = raw.split_once("://").ok_or("unsupported protocol scheme")?;
    let https = match scheme.to_lowercase().as_str() {
        "https" => true,
        "http" => false,
        other => return Err(format!("unsupported protocol scheme \"{other}\"")),
    };
    let rest = rest.split('#').next().unwrap_or("");
    let end = rest.find(['/', '?']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(end);
    let (userinfo, hostport) = match authority.rfind('@') {
        Some(i) => (Some(&authority[..i]), &authority[i + 1..]),
        None => (None, authority),
    };
    let (host, port) = if let Some(stripped) = hostport.strip_prefix('[') {
        let close = stripped.find(']').ok_or("invalid host")?;
        let port = stripped[close + 1..].strip_prefix(':').unwrap_or("");
        (stripped[..close].to_string(), port)
    } else if let Some(i) = hostport.rfind(':') {
        (hostport[..i].to_string(), &hostport[i + 1..])
    } else {
        (hostport.to_string(), "")
    };
    if host.is_empty() {
        return Err("no Host in request URL".into());
    }
    let port = if port.is_empty() { if https { 443 } else { 80 } } else { port.parse::<u16>().map_err(|_| "invalid port".to_string())? };
    let path = if tail.is_empty() {
        "/".to_string()
    } else if tail.starts_with('?') {
        format!("/{tail}")
    } else {
        tail.to_string()
    };
    let auth = userinfo.map(|u| {
        let (user, pass) = u.split_once(':').unwrap_or((u, ""));
        use base64::Engine;
        base64::engine::general_purpose::STANDARD.encode(format!("{}:{}", super::links::path_unescape(user).unwrap_or_default(), super::links::path_unescape(pass).unwrap_or_default()))
    });
    Ok(Url { https, host, port, path, auth })
}

fn resolve(base: &Url, location: &str) -> String {
    let scheme = if base.https { "https" } else { "http" };
    let hostport = if base.host.contains(':') { format!("[{}]:{}", base.host, base.port) } else { format!("{}:{}", base.host, base.port) };
    if location.contains("://") {
        location.to_string()
    } else if let Some(rest) = location.strip_prefix("//") {
        format!("{scheme}://{rest}")
    } else if location.starts_with('/') {
        format!("{scheme}://{hostport}{location}")
    } else {
        let dir = base.path.split('?').next().unwrap_or("/");
        let dir = &dir[..dir.rfind('/').map(|i| i + 1).unwrap_or(0)];
        format!("{scheme}://{hostport}{dir}{location}")
    }
}

async fn socks5_connect(host: &str, port: u16) -> Result<TcpStream, String> {
    let proxy = format!("127.0.0.1:{SOCKS_PORT}");
    let mut s = TcpStream::connect(&proxy).await.map_err(|e| format!("proxyconnect tcp: dial tcp {proxy}: {}", crate::util::os_msg(&e)))?;
    let fail = |e: io::Error| format!("socks connect tcp {proxy}->{host}:{port}: {e}");
    s.write_all(&[5, 1, 0]).await.map_err(fail)?;
    let mut reply = [0u8; 2];
    s.read_exact(&mut reply).await.map_err(fail)?;
    if reply != [5, 0] {
        return Err(format!("socks connect tcp {proxy}->{host}:{port}: server does not support no authentication"));
    }
    let mut req = vec![5, 1, 0];
    match host.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V4(a)) => {
            req.push(1);
            req.extend_from_slice(&a.octets());
        }
        Ok(std::net::IpAddr::V6(a)) => {
            req.push(4);
            req.extend_from_slice(&a.octets());
        }
        Err(_) => {
            req.push(3);
            req.push(host.len().min(255) as u8);
            req.extend_from_slice(&host.as_bytes()[..host.len().min(255)]);
        }
    }
    req.extend_from_slice(&port.to_be_bytes());
    s.write_all(&req).await.map_err(fail)?;
    let mut head = [0u8; 4];
    s.read_exact(&mut head).await.map_err(fail)?;
    if head[1] != 0 {
        return Err(format!("socks connect tcp {proxy}->{host}:{port}: unknown error (reply code {})", head[1]));
    }
    let skip = match head[3] {
        1 => 4 + 2,
        4 => 16 + 2,
        3 => {
            let mut l = [0u8; 1];
            s.read_exact(&mut l).await.map_err(fail)?;
            l[0] as usize + 2
        }
        _ => return Err(format!("socks connect tcp {proxy}->{host}:{port}: unknown address type")),
    };
    let mut rest = vec![0u8; skip];
    s.read_exact(&mut rest).await.map_err(fail)?;
    Ok(s)
}

async fn connect(url: &Url, via_proxy: bool) -> Result<Box<dyn Io>, String> {
    let tcp = if via_proxy {
        socks5_connect(&url.host, url.port).await?
    } else {
        dial_marked(&url.host, url.port, Duration::from_secs(10)).await.map_err(|e| format!("dial tcp {}:{}: {}", url.host, url.port, if e.kind() == io::ErrorKind::TimedOut { "i/o timeout".to_string() } else { crate::util::os_msg(&e) }))?
    };
    if !url.https {
        return Ok(Box::new(tcp));
    }
    let roots = crate::speedtest::load_ca_roots()?;
    let provider = std::sync::Arc::new(rustls::crypto::ring::default_provider());
    let mut config = rustls::ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13, &rustls::version::TLS12])
        .map_err(|e| e.to_string())?
        .with_root_certificates(roots)
        .with_no_client_auth();
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    let connector = tokio_rustls::TlsConnector::from(std::sync::Arc::new(config));
    let name = rustls::pki_types::ServerName::try_from(url.host.clone()).map_err(|e| e.to_string())?;
    let wait = Duration::from_secs(if via_proxy { 20 } else { 10 });
    let tls = tokio::time::timeout(wait, connector.connect(name, tcp)).await.map_err(|_| "net/http: TLS handshake timeout".to_string())?.map_err(|e| format!("tls: {e}"))?;
    Ok(Box::new(tls))
}

/// One request to one URL; returns status, Location header and the (possibly
/// gzip decoded) body capped at `limit + 1` bytes.
async fn fetch_once(url: &Url, client: &Client, user_agent: &str, limit: u64) -> Result<(u16, Option<String>, Vec<u8>), String> {
    let io = connect(url, client.via_proxy).await?;
    let (mut sender, conn) = hyper::client::conn::http1::handshake::<_, Empty<Bytes>>(hyper_util::rt::TokioIo::new(io)).await.map_err(|e| e.to_string())?;
    let driver = tokio::spawn(async move {
        let _ = conn.await;
    });
    let host_header = if url.host.contains(':') { format!("[{}]", url.host) } else { url.host.clone() };
    let default_port = if url.https { 443 } else { 80 };
    let host_header = if url.port == default_port { host_header } else { format!("{host_header}:{}", url.port) };
    let mut builder = hyper::Request::builder().method("GET").uri(&url.path).header("host", host_header).header("user-agent", user_agent).header("accept-encoding", "gzip");
    if let Some(a) = &url.auth {
        builder = builder.header("authorization", format!("Basic {a}"));
    }
    let request = builder.body(Empty::<Bytes>::new()).map_err(|e| e.to_string())?;
    let result = async {
        let response = sender.send_request(request).await.map_err(|e| e.to_string())?;
        let status = response.status().as_u16();
        let location = response.headers().get("location").and_then(|v| v.to_str().ok()).map(String::from);
        let gzip = response.headers().get("content-encoding").and_then(|v| v.to_str().ok()).is_some_and(|v| v.eq_ignore_ascii_case("gzip"));
        let mut body = response.into_body();
        let mut data: Vec<u8> = Vec::new();
        while let Some(frame) = body.frame().await {
            let frame = frame.map_err(|e| e.to_string())?;
            if let Some(chunk) = frame.data_ref() {
                data.extend_from_slice(chunk);
                if data.len() as u64 > limit && !gzip {
                    break;
                }
            }
        }
        if gzip && status == 200 {
            let mut out = Vec::new();
            flate2::read::GzDecoder::new(&data[..]).take(limit + 1).read_to_end(&mut out).map_err(|e| e.to_string())?;
            data = out;
        }
        Ok::<_, String>((status, location, data))
    }
    .await;
    driver.abort();
    result
}

/// `httpGetLimited`: GET following up to 10 redirects, status 200 only,
/// body capped at `limit` bytes.
pub async fn get_limited(cancel: &Cancel, client: Client, target: &str, limit: u64, user_agent: &str) -> Result<Vec<u8>, String> {
    let work = async {
        let mut current = target.to_string();
        for hop in 0..=10 {
            let url = parse_url(&current).map_err(|e| format!("Get {}: {e}", crate::v2raya::links::go_quote(&current)))?;
            let (status, location, data) = fetch_once(&url, &client, user_agent, limit).await.map_err(|e| format!("Get {}: {e}", crate::v2raya::links::go_quote(&current)))?;
            if matches!(status, 301 | 302 | 303 | 307 | 308) {
                if let Some(loc) = location.filter(|l| !l.is_empty()) {
                    if hop == 10 {
                        return Err(format!("Get {}: stopped after 10 redirects", crate::v2raya::links::go_quote(&current)));
                    }
                    current = resolve(&url, &loc);
                    continue;
                }
            }
            if status != 200 {
                return Err(format!("server answered HTTP {status}"));
            }
            if data.len() as u64 > limit {
                return Err("download is larger than the allowed size".into());
            }
            return Ok(data);
        }
        Err("stopped after 10 redirects".into())
    };
    tokio::select! {
        r = tokio::time::timeout(client.timeout, work) => match r {
            Ok(v) => v,
            Err(_) => Err(format!("Get {}: context deadline exceeded (Client.Timeout exceeded while awaiting headers)", crate::v2raya::links::go_quote(target))),
        },
        _ = cancel.cancelled() => Err(format!("Get {}: context canceled", crate::v2raya::links::go_quote(target))),
    }
}
