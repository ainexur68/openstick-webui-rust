//! HTTP plumbing: request/response types, the `secure` middleware (headers,
//! same-origin, session and CSRF checks), static assets and the connection
//! loops. Route handlers live in `routes.rs`.

use crate::app::{App, Session};
use bytes::Bytes;
use http_body_util::{BodyExt, Full, Limited};
use hyper::body::{Frame, Incoming};
use hyper::header::{HeaderName, HeaderValue};
use hyper::upgrade::OnUpgrade;
use hyper::{HeaderMap, Method, Response, StatusCode};
use serde::Serialize;
use std::convert::Infallible;
use std::io;
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::sync::{mpsc, watch};

pub type RespBody = http_body_util::combinators::BoxBody<Bytes, io::Error>;
pub type Resp = Response<RespBody>;

/// Largest request body any `/api/` endpoint accepts.
pub const MAX_API_BODY: usize = 16 << 20;

// ---------------------------------------------------------------------------
// Responses
// ---------------------------------------------------------------------------

pub fn full(bytes: impl Into<Bytes>) -> RespBody {
    Full::new(bytes.into()).map_err(|never: Infallible| match never {}).boxed()
}

pub fn empty() -> RespBody {
    full(Bytes::new())
}

/// `respond`: 200 JSON with Go encoder framing (trailing newline).
pub fn respond<T: Serialize>(value: &T) -> Resp {
    json_status(200, value)
}

pub fn json_status<T: Serialize>(status: u16, value: &T) -> Resp {
    let mut body = serde_json::to_vec(value).unwrap_or_else(|_| b"null".to_vec());
    body.push(b'\n');
    let mut resp = Response::new(full(body));
    *resp.status_mut() = StatusCode::from_u16(status).unwrap_or(StatusCode::OK);
    resp.headers_mut().insert("content-type", HeaderValue::from_static("application/json"));
    resp
}

/// `fail`: `{"error": message}` with the given status.
pub fn fail(status: u16, message: &str) -> Resp {
    json_status(status, &serde_json::json!({ "error": message }))
}

pub fn text_status(status: u16, body: &str) -> Resp {
    let mut resp = Response::new(full(body.to_string()));
    *resp.status_mut() = StatusCode::from_u16(status).unwrap_or(StatusCode::OK);
    resp.headers_mut().insert("content-type", HeaderValue::from_static("text/plain; charset=utf-8"));
    resp
}

pub fn set_header(resp: &mut Resp, name: &'static str, value: &str) {
    if let Ok(v) = HeaderValue::from_str(value) {
        resp.headers_mut().insert(HeaderName::from_static(name), v);
    }
}

/// Streams data produced by a task through a bounded channel.
pub struct ChanBody {
    rx: mpsc::Receiver<io::Result<Bytes>>,
}

impl ChanBody {
    pub fn channel() -> (mpsc::Sender<io::Result<Bytes>>, RespBody) {
        let (tx, rx) = mpsc::channel(4);
        (tx, ChanBody { rx }.boxed())
    }
}

impl hyper::body::Body for ChanBody {
    type Data = Bytes;
    type Error = io::Error;
    fn poll_frame(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Result<Frame<Bytes>, io::Error>>> {
        self.rx.poll_recv(cx).map(|o| o.map(|r| r.map(Frame::data)))
    }
}

// ---------------------------------------------------------------------------
// Requests
// ---------------------------------------------------------------------------

#[allow(dead_code)] // Bytes bodies are used by tests and internal callers
pub enum Body {
    Incoming(Incoming),
    Bytes(Bytes),
}

pub struct Rq {
    pub method: Method,
    pub path: String,
    pub raw_query: String,
    pub headers: HeaderMap,
    pub remote_ip: String,
    pub tls: bool,
    pub body: Option<Body>,
    pub on_upgrade: Option<OnUpgrade>,
    pub session: Option<Session>,
}

impl Rq {
    /// Builds an in-memory request (used by tests and internal callers).
    #[allow(dead_code)]
    pub fn test(method: &str, uri: &str, body: &[u8]) -> Rq {
        let (target, tls) = match uri.strip_prefix("https://") {
            Some(rest) => (rest, true),
            None => (uri.strip_prefix("http://").unwrap_or(uri), false),
        };
        let (host, path_q) = if uri.contains("://") {
            match target.find('/') {
                Some(i) => (&target[..i], &target[i..]),
                None => (target, "/"),
            }
        } else {
            ("example.com", target)
        };
        let (raw_path, raw_query) = path_q.split_once('?').unwrap_or((path_q, ""));
        let mut headers = HeaderMap::new();
        headers.insert("host", HeaderValue::from_str(host).unwrap());
        Rq {
            method: Method::from_bytes(method.as_bytes()).unwrap(),
            path: crate::util::percent_decode(raw_path, false),
            raw_query: raw_query.to_string(),
            headers,
            remote_ip: "192.0.2.10".into(),
            tls,
            body: Some(Body::Bytes(Bytes::copy_from_slice(body))),
            on_upgrade: None,
            session: None,
        }
    }

    pub fn header(&self, name: &str) -> &str {
        self.headers.get(name).and_then(|v| v.to_str().ok()).unwrap_or("")
    }
    #[allow(dead_code)]
    pub fn set_header(&mut self, name: &'static str, value: &str) {
        self.headers.insert(HeaderName::from_static(name), HeaderValue::from_str(value).unwrap());
    }
    pub fn host(&self) -> &str {
        self.header("host")
    }
    /// First value of a query parameter (`r.URL.Query().Get`).
    pub fn query(&self, key: &str) -> String {
        crate::util::parse_query(&self.raw_query).into_iter().find(|(k, _)| k == key).map(|(_, v)| v).unwrap_or_default()
    }
    pub fn cookie(&self, name: &str) -> Option<String> {
        for line in self.headers.get_all("cookie") {
            for part in line.to_str().unwrap_or("").split(';') {
                if let Some((k, v)) = part.trim().split_once('=') {
                    if k == name {
                        return Some(v.trim_matches('"').to_string());
                    }
                }
            }
        }
        None
    }

    /// Reads at most `limit` bytes (and never more than the API-wide cap).
    pub async fn body_bytes(&mut self, limit: usize) -> Result<Bytes, String> {
        let limit = limit.min(MAX_API_BODY);
        match self.body.take() {
            None => Ok(Bytes::new()),
            Some(Body::Bytes(b)) => {
                if b.len() > limit {
                    Err("http: request body too large".into())
                } else {
                    Ok(b)
                }
            }
            Some(Body::Incoming(inc)) => {
                let fut = Limited::new(inc, limit).collect();
                match tokio::time::timeout(Duration::from_secs(120), fut).await {
                    Ok(Ok(c)) => Ok(c.to_bytes()),
                    Ok(Err(e)) => {
                        let s = e.to_string();
                        if s.contains("length limit") {
                            Err("http: request body too large".into())
                        } else {
                            Err(s)
                        }
                    }
                    Err(_) => Err("i/o timeout".into()),
                }
            }
        }
    }

    /// `decode`: strict JSON body (unknown fields rejected by the target type).
    pub async fn decode<T: serde::de::DeserializeOwned>(&mut self, limit: usize) -> Result<T, Resp> {
        let bytes = self.body_bytes(limit).await.map_err(|e| fail(400, &format!("Invalid request: {e}")))?;
        serde_json::from_slice(&bytes).map_err(|e| fail(400, &format!("Invalid request: {e}")))
    }
}

// ---------------------------------------------------------------------------
// Same origin and middleware
// ---------------------------------------------------------------------------

/// Parses `scheme://host` of an Origin value the way `url.Parse` would (host excludes userinfo).
fn origin_parts(origin: &str) -> Option<(String, String)> {
    let (scheme, rest) = origin.split_once("://")?;
    if scheme.is_empty() || !scheme.bytes().all(|c| c.is_ascii_alphanumeric() || b"+-.".contains(&c)) {
        return None;
    }
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..end];
    let host = authority.rsplit_once('@').map(|(_, h)| h).unwrap_or(authority);
    Some((scheme.to_ascii_lowercase(), host.to_string()))
}

pub fn same_origin(rq: &Rq) -> bool {
    if rq.header("sec-fetch-site") == "cross-site" {
        // A top-level page load from a link or bookmark is fine; the app shell is public.
        return rq.header("sec-fetch-mode") == "navigate" && (rq.method == Method::GET || rq.method == Method::HEAD) && !rq.path.starts_with("/api/");
    }
    let origin = rq.header("origin");
    if origin.is_empty() {
        return true;
    }
    let scheme = if rq.tls { "https" } else { "http" };
    match origin_parts(origin) {
        Some((s, h)) => h == rq.host() && s == scheme,
        None => false,
    }
}

fn ct_eq(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

const CSP: &str = "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src 'self' ws: wss:; font-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'";

fn add_security_headers(resp: &mut Resp) {
    let h = resp.headers_mut();
    h.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
    h.insert("x-frame-options", HeaderValue::from_static("DENY"));
    h.insert("referrer-policy", HeaderValue::from_static("same-origin"));
    h.insert("content-security-policy", HeaderValue::from_static(CSP));
}

/// Full pipeline for one request: security checks, routing, response headers.
pub async fn handle_request(app: &Arc<App>, mut rq: Rq) -> Resp {
    let mut resp = 'done: {
        if !same_origin(&rq) {
            break 'done fail(403, "Cross-origin requests are not allowed");
        }
        let api = rq.path.starts_with("/api/");
        let mut early: Option<Resp> = None;
        if api && rq.path != "/api/login" && rq.path != "/api/session" {
            let token = rq.cookie("openstick_session");
            let session = token.and_then(|t| app.session_for_token(&t));
            match session {
                None => early = Some(fail(401, "Sign in to continue")),
                Some(s) => {
                    if rq.method != Method::GET && rq.method != Method::HEAD && !ct_eq(rq.header("x-csrf-token"), &s.csrf) {
                        early = Some(fail(403, "Invalid security token. Sign in again."));
                    } else if rq.path == "/api/terminal" && !ct_eq(&rq.query("csrf"), &s.csrf) {
                        early = Some(fail(403, "Invalid terminal token"));
                    } else {
                        rq.session = Some(s);
                    }
                }
            }
        }
        let mut resp = match early {
            Some(r) => r,
            None => crate::routes::dispatch(app, rq).await,
        };
        if api {
            resp.headers_mut().entry("cache-control").or_insert(HeaderValue::from_static("no-store"));
        }
        resp
    };
    add_security_headers(&mut resp);
    resp
}

// ---------------------------------------------------------------------------
// Static assets
// ---------------------------------------------------------------------------

include!(concat!(env!("OUT_DIR"), "/assets.rs"));

type Lookup = Box<dyn Fn(&str) -> Option<Bytes> + Send + Sync>;

pub struct Assets {
    lookup: Lookup,
}

impl Assets {
    pub fn embedded() -> Assets {
        Assets { lookup: Box::new(|name| EMBEDDED.iter().find(|(n, _)| *n == name).map(|(_, d)| Bytes::from_static(d))) }
    }
    #[allow(dead_code)]
    pub fn from_files(files: Vec<(&'static str, &'static str)>) -> Assets {
        Assets { lookup: Box::new(move |name| files.iter().find(|(n, _)| *n == name).map(|(_, d)| Bytes::from_static(d.as_bytes()))) }
    }
    pub fn get(&self, name: &str) -> Option<Bytes> {
        (self.lookup)(name)
    }
}

fn content_type(name: &str) -> &'static str {
    match name.rsplit('.').next().unwrap_or("") {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "ico" => "image/vnd.microsoft.icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "txt" => "text/plain; charset=utf-8",
        "wasm" => "application/wasm",
        _ => "application/octet-stream",
    }
}

/// `GET /`: assets, SPA fallback to `index.html`, cache rules.
pub fn serve_static(app: &App, path: &str) -> Resp {
    let mut path = path.to_string();
    let mut file = path.trim_start_matches('/').to_string();
    if path != "/" && app.assets.get(&file).is_none() {
        path = "/".into();
    }
    if path == "/" {
        file = "index.html".into();
    }
    if path == "/index.html" {
        // net/http.FileServer redirects index.html to its directory.
        let mut r = Response::new(empty());
        *r.status_mut() = StatusCode::MOVED_PERMANENTLY;
        set_header(&mut r, "location", "./");
        return r;
    }
    let Some(data) = app.assets.get(&file) else {
        return text_status(404, "404 page not found\n");
    };
    let mut resp = Response::new(full(data));
    set_header(&mut resp, "content-type", content_type(&file));
    if path.starts_with("/assets/") {
        set_header(&mut resp, "cache-control", "public, max-age=31536000, immutable");
    } else {
        set_header(&mut resp, "cache-control", "no-cache");
    }
    resp
}

// ---------------------------------------------------------------------------
// HTTP to HTTPS redirect
// ---------------------------------------------------------------------------

pub struct HttpsRedirect {
    port: String,
}

/// `httpsRedirect`: only the port of the HTTPS listen address is needed.
pub fn https_redirect(listen: &str) -> Result<HttpsRedirect, String> {
    let port = listen.rsplit_once(':').map(|(_, p)| p).unwrap_or("");
    if port.is_empty() || !listen.contains(':') {
        return Err("HTTPS listen address must include a port".into());
    }
    Ok(HttpsRedirect { port: port.to_string() })
}

impl HttpsRedirect {
    pub fn handle(&self, method: &Method, host: &str, raw_path: &str, raw_query: &str) -> Resp {
        let mut resp = self.build(method, host, raw_path, raw_query);
        set_header(&mut resp, "cache-control", "no-store");
        resp
    }

    fn build(&self, method: &Method, host: &str, raw_path: &str, raw_query: &str) -> Resp {
        if method != Method::GET && method != Method::HEAD {
            return fail(400, "Use HTTPS directly; HTTP only redirects navigation");
        }
        let hostname = match parse_hostname(host) {
            Some(h) => h,
            None => return fail(400, "Invalid host"),
        };
        let joined = if hostname.contains(':') { format!("[{hostname}]:{}", self.port) } else { format!("{hostname}:{}", self.port) };
        let authority = if self.port == "443" { joined.strip_suffix(":443").unwrap_or(&joined).to_string() } else { joined };
        let mut target = format!("https://{authority}{raw_path}");
        if !raw_query.is_empty() {
            target.push('?');
            target.push_str(raw_query);
        }
        let mut resp = if method == Method::GET {
            let esc = target.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&#34;").replace('\'', "&#39;");
            let mut r = Response::new(full(format!("<a href=\"{esc}\">Permanent Redirect</a>.\n\n")));
            set_header(&mut r, "content-type", "text/html; charset=utf-8");
            r
        } else {
            Response::new(empty())
        };
        *resp.status_mut() = StatusCode::PERMANENT_REDIRECT;
        set_header(&mut resp, "location", &target);
        resp
    }
}

/// Hostname part of a Host header (no userinfo, path, query or fragment allowed).
fn parse_hostname(host: &str) -> Option<String> {
    if host.is_empty() || host.contains(['@', '/', '?', '#', ' ']) {
        return None;
    }
    let name = if let Some(rest) = host.strip_prefix('[') {
        let (inner, tail) = rest.split_once(']')?;
        if !(tail.is_empty() || tail.starts_with(':')) {
            return None;
        }
        inner.to_string()
    } else {
        match host.rsplit_once(':') {
            Some((h, p)) if p.bytes().all(|c| c.is_ascii_digit()) => h.to_string(),
            Some(_) => return None,
            None => host.to_string(),
        }
    };
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

// ---------------------------------------------------------------------------
// Connections
// ---------------------------------------------------------------------------

/// Wraps a stream and records the time of the last byte moved, for idle timeouts.
pub struct Watched<S> {
    inner: S,
    last: Arc<AtomicU64>,
    epoch: Instant,
}

impl<S> Watched<S> {
    fn touch(&self) {
        self.last.store(self.epoch.elapsed().as_secs(), Ordering::Relaxed);
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for Watched<S> {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        let r = Pin::new(&mut self.inner).poll_read(cx, buf);
        if matches!(r, Poll::Ready(Ok(()))) {
            self.touch();
        }
        r
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for Watched<S> {
    fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        let r = Pin::new(&mut self.inner).poll_write(cx, buf);
        if matches!(r, Poll::Ready(Ok(_))) {
            self.touch();
        }
        r
    }
    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }
    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

/// How requests on one connection are answered.
#[derive(Clone)]
pub enum Handler {
    App(Arc<App>),
    Redirect(Arc<HttpsRedirect>),
}

fn remote_text(addr: std::net::SocketAddr) -> String {
    addr.ip().to_canonical().to_string()
}

/// Serves one connection until it closes, idles out (60 s) or shutdown is signalled.
pub async fn serve_connection<S>(stream: S, handler: Handler, remote: std::net::SocketAddr, tls: bool, mut shutdown: watch::Receiver<bool>)
where
    S: AsyncRead + AsyncWrite + Send + Unpin + 'static,
{
    use hyper_util::rt::{TokioIo, TokioTimer};
    let last = Arc::new(AtomicU64::new(0));
    let epoch = Instant::now();
    let inflight = Arc::new(AtomicUsize::new(0));
    let io = TokioIo::new(Watched { inner: stream, last: last.clone(), epoch });
    let remote_ip = remote_text(remote);
    let inflight_svc = inflight.clone();
    let service = hyper::service::service_fn(move |mut req: hyper::Request<Incoming>| {
        let handler = handler.clone();
        let remote_ip = remote_ip.clone();
        let inflight = inflight_svc.clone();
        async move {
            inflight.fetch_add(1, Ordering::Relaxed);
            let on_upgrade = hyper::upgrade::on(&mut req);
            let (parts, body) = req.into_parts();
            let raw_path = parts.uri.path().to_string();
            let raw_query = parts.uri.query().unwrap_or("").to_string();
            let mut headers = parts.headers;
            if headers.get("host").is_none() {
                if let Some(a) = parts.uri.authority() {
                    if let Ok(v) = HeaderValue::from_str(a.as_str()) {
                        headers.insert("host", v);
                    }
                }
            }
            let resp = match handler {
                Handler::Redirect(r) => {
                    let host = headers.get("host").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
                    r.handle(&parts.method, &host, &raw_path, &raw_query)
                }
                Handler::App(app) => {
                    let rq = Rq {
                        method: parts.method,
                        path: crate::util::percent_decode(&raw_path, false),
                        raw_query,
                        headers,
                        remote_ip,
                        tls,
                        body: Some(Body::Incoming(body)),
                        on_upgrade: Some(on_upgrade),
                        session: None,
                    };
                    handle_request(&app, rq).await
                }
            };
            inflight.fetch_sub(1, Ordering::Relaxed);
            Ok::<_, Infallible>(resp)
        }
    });
    let mut builder = hyper::server::conn::http1::Builder::new();
    // hyper arms the header timeout while a keep-alive connection waits for its next
    // request, so it doubles as Go's 60 s IdleTimeout (Go's 10 s ReadHeaderTimeout
    // cannot be expressed separately).
    builder.timer(TokioTimer::new()).header_read_timeout(Duration::from_secs(60)).max_buf_size(32 << 10);
    let conn = builder.serve_connection(io, service).with_upgrades();
    tokio::pin!(conn);
    let mut tick = tokio::time::interval(Duration::from_secs(15));
    loop {
        tokio::select! {
            r = conn.as_mut() => { let _ = r; break; }
            _ = tick.tick() => {
                let idle = epoch.elapsed().as_secs().saturating_sub(last.load(Ordering::Relaxed));
                if inflight.load(Ordering::Relaxed) == 0 && idle > 60 { break; }
            }
            _ = shutdown.changed() => { conn.as_mut().graceful_shutdown(); }
        }
    }
}
