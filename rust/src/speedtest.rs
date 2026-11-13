//! Internet speed test against speed.cloudflare.com (speedtest.go).

use crate::app::{App, VERSION};
use crate::exec::{BoxFuture, JobCtx, Out};
use crate::http::{respond, Resp, Rq};
use crate::util::Time;
use bytes::Bytes;
use hyper::body::{Body as _, Frame, Incoming};
use serde::Serialize;
use serde_json::json;
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncReadExt, ReadBuf};

pub const SPEEDTEST_HOST: &str = "speed.cloudflare.com";
pub const DOWNLOAD_SIZE: u64 = 25 << 20;
pub const UPLOAD_SIZE: u64 = 10 << 20;

#[derive(Serialize, Clone, Debug)]
pub struct SpeedtestResult {
    pub time: Time,
    pub provider: String,
    #[serde(rename = "latencyMS")]
    pub latency_ms: f64,
    #[serde(rename = "downloadMbps")]
    pub download_mbps: f64,
    #[serde(rename = "uploadMbps")]
    pub upload_mbps: f64,
    #[serde(rename = "downloadBytes")]
    pub download: i64,
    #[serde(rename = "uploadBytes")]
    pub upload: i64,
}

/// Transport failure; `trust` marks certificate verification problems.
#[derive(Debug, Clone)]
pub struct SpeedError {
    pub trust: bool,
    pub msg: String,
}

impl SpeedError {
    pub fn other(msg: impl Into<String>) -> SpeedError {
        SpeedError { trust: false, msg: msg.into() }
    }
}

pub struct SpeedResponse {
    pub status: u16,
    pub body: Box<dyn AsyncRead + Send + Unpin>,
}

pub type UploadBody = (Box<dyn AsyncRead + Send + Unpin>, u64);

/// One HTTPS request/response exchange with the provider.
pub trait Transport: Send + Sync {
    fn send(&self, method: &'static str, path: String, upload: Option<UploadBody>) -> BoxFuture<Result<SpeedResponse, SpeedError>>;
}

/// Counts bytes as the transport consumes them.
struct Counted<R> {
    inner: R,
    count: Arc<AtomicU64>,
}

impl<R: AsyncRead + Unpin> AsyncRead for Counted<R> {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<std::io::Result<()>> {
        let before = buf.filled().len();
        let r = Pin::new(&mut self.inner).poll_read(cx, buf);
        if let Poll::Ready(Ok(())) = &r {
            self.count.fetch_add((buf.filled().len() - before) as u64, Ordering::Relaxed);
        }
        r
    }
}

/// Incompressible random data without allocating the whole upload.
struct RandomReader {
    left: u64,
}

impl AsyncRead for RandomReader {
    fn poll_read(mut self: Pin<&mut Self>, _cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<std::io::Result<()>> {
        let n = (buf.remaining() as u64).min(self.left) as usize;
        if n > 0 {
            let slice = buf.initialize_unfilled_to(n);
            crate::util::fill_random(slice);
            buf.advance(n);
            self.left -= n as u64;
        }
        Poll::Ready(Ok(()))
    }
}

async fn drain(body: &mut (dyn AsyncRead + Send + Unpin), limit: u64) -> Result<u64, String> {
    let mut total = 0u64;
    let mut buf = vec![0u8; 32 << 10];
    while total < limit {
        let want = buf.len().min((limit - total) as usize);
        match body.read(&mut buf[..want]).await {
            Ok(0) => break,
            Ok(n) => total += n as u64,
            Err(e) => return Err(e.to_string()),
        }
    }
    Ok(total)
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

async fn request(t: &dyn Transport, method: &'static str, path: String, upload: Option<UploadBody>) -> Result<SpeedResponse, SpeedError> {
    let response = tokio::time::timeout(Duration::from_secs(45), t.send(method, path, upload)).await.map_err(|_| SpeedError::other("request timed out"))??;
    if response.status != 200 {
        return Err(SpeedError::other(format!("speed test provider returned HTTP {}", response.status)));
    }
    Ok(response)
}

pub async fn measure_speedtest(t: &dyn Transport, out: &Out) -> Result<SpeedtestResult, SpeedError> {
    let mut latency_ms = 0.0;
    out.write_str("Testing the stick's current default internet route against speed.cloudflare.com.\n");
    out.write_str("Single-connection estimate; transfers up to 25 MiB down + 10 MiB up, plus protocol overhead.\n");
    out.write_str("Measuring HTTPS latency (3 requests)\u{2026}\n");
    for _ in 0..3 {
        let start = Instant::now();
        let mut response = request(t, "GET", "/__down?bytes=0".into(), None).await.map_err(|e| SpeedError { msg: format!("latency: {}", e.msg), ..e })?;
        let n = drain(&mut *response.body, 1025).await;
        match n {
            Ok(n) if n <= 1024 => {}
            _ => return Err(SpeedError::other("latency: unexpected or incomplete provider response")),
        }
        latency_ms += ms(start.elapsed()) / 3.0;
    }
    out.write_str(&format!("Latency: {latency_ms:.1} ms (includes connection setup on the first request)\nDownloading\u{2026}\n"));
    let start = Instant::now();
    let mut response = request(t, "GET", format!("/__down?bytes={DOWNLOAD_SIZE}"), None).await.map_err(|e| SpeedError { msg: format!("download: {}", e.msg), ..e })?;
    let download = drain(&mut *response.body, DOWNLOAD_SIZE + 1).await.map_err(|e| SpeedError::other(format!("download: {e}")))?;
    if download != DOWNLOAD_SIZE {
        return Err(SpeedError::other("download: provider returned an unexpected number of bytes"));
    }
    let download_mbps = download as f64 * 8.0 / start.elapsed().as_secs_f64() / 1e6;
    out.write_str(&format!("Download: {download_mbps:.2} Mbps\nUploading\u{2026}\n"));
    let start = Instant::now();
    let count = Arc::new(AtomicU64::new(0));
    let body: Box<dyn AsyncRead + Send + Unpin> = Box::new(Counted { inner: RandomReader { left: UPLOAD_SIZE }, count: count.clone() });
    let mut response = request(t, "POST", "/__up".into(), Some((body, UPLOAD_SIZE))).await.map_err(|e| SpeedError { msg: format!("upload: {}", e.msg), ..e })?;
    match drain(&mut *response.body, 65537).await {
        Ok(n) if n <= 65536 => {}
        _ => return Err(SpeedError::other("upload: unexpected or incomplete provider response")),
    }
    let upload = count.load(Ordering::Relaxed);
    if upload != UPLOAD_SIZE {
        return Err(SpeedError::other("upload: provider responded before the upload completed"));
    }
    let upload_mbps = upload as f64 * 8.0 / start.elapsed().as_secs_f64() / 1e6;
    out.write_str(&format!("Upload: {upload_mbps:.2} Mbps\nComplete. Results are estimates, not a guarantee of carrier line speed.\n"));
    Ok(SpeedtestResult { time: Time::now(), provider: "Cloudflare".into(), latency_ms, download_mbps, upload_mbps, download: download as i64, upload: upload as i64 })
}

pub fn explain_speedtest_tls(err: SpeedError) -> String {
    if err.trust {
        format!("cannot verify the speed test provider: install/update Debian's ca-certificates package and restart openstick-webui (do not trust the console's self-signed certificate for internet servers): {}", err.msg)
    } else {
        err.msg
    }
}

pub async fn run_speedtest(app: &Arc<App>, ctx: JobCtx) -> Result<(), String> {
    let work = async {
        let roots = load_ca_roots()?;
        let transport = Provider::new(roots);
        let result = measure_speedtest(&transport, &ctx.out).await.map_err(explain_speedtest_tls)?;
        app.inner.lock().unwrap().speedtest = Some(result);
        Ok(())
    };
    tokio::select! {
        r = tokio::time::timeout(Duration::from_secs(120), work) => r.unwrap_or_else(|_| Err("context deadline exceeded".into())),
        _ = ctx.cancel.cancelled() => Err("context canceled".into()),
    }
}

pub async fn speedtest_status(app: &Arc<App>, _rq: Rq) -> Resp {
    let inner = app.inner.lock().unwrap();
    let current = inner.jobs.values().filter(|j| j.label == "speedtest.run").max_by_key(|j| j.started);
    let (mut status, mut id, mut message) = ("idle".to_string(), String::new(), String::new());
    if let Some(j) = current {
        status = j.status.clone();
        id = j.id.clone();
        if status == "failed" || status == "cancelled" {
            message = "The latest speed test did not complete. Device output is shown below; the last successful result is preserved.".into();
        }
    }
    respond(&json!({"result": inner.speedtest, "status": status, "job": id, "error": message}))
}

// ---------------------------------------------------------------------------
// Real HTTPS transport
// ---------------------------------------------------------------------------

pub fn load_ca_roots() -> Result<rustls::RootCertStore, String> {
    use rustls::pki_types::{pem::PemObject, CertificateDer};
    let mut store = rustls::RootCertStore::empty();
    for path in ["/etc/ssl/certs/ca-certificates.crt", "/etc/pki/tls/certs/ca-bundle.crt", "/etc/ssl/ca-bundle.pem", "/etc/ssl/cert.pem"] {
        if let Ok(data) = std::fs::read(path) {
            for cert in CertificateDer::pem_slice_iter(&data).flatten() {
                let _ = store.add(cert);
            }
            if !store.is_empty() {
                break;
            }
        }
    }
    if store.is_empty() {
        return Err("trusted HTTPS CA certificates are missing: install Debian's ca-certificates package in Packages (or run sudo apt-get install ca-certificates), then restart openstick-webui; do not disable TLS verification".into());
    }
    Ok(store)
}

type Sender = hyper::client::conn::http1::SendRequest<ReaderBody>;

/// Request body that streams from an `AsyncRead` with a known length.
pub struct ReaderBody {
    reader: Box<dyn AsyncRead + Send + Unpin>,
    buf: Vec<u8>,
}

impl hyper::body::Body for ReaderBody {
    type Data = Bytes;
    type Error = std::io::Error;
    fn poll_frame(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Result<Frame<Bytes>, std::io::Error>>> {
        let this = &mut *self;
        if this.buf.is_empty() {
            this.buf.resize(16 << 10, 0);
        }
        let mut rb = ReadBuf::new(&mut this.buf);
        match Pin::new(&mut this.reader).poll_read(cx, &mut rb) {
            Poll::Pending => Poll::Pending,
            Poll::Ready(Err(e)) => Poll::Ready(Some(Err(e))),
            Poll::Ready(Ok(())) => {
                let n = rb.filled().len();
                if n == 0 {
                    Poll::Ready(None)
                } else {
                    Poll::Ready(Some(Ok(Frame::data(Bytes::copy_from_slice(&this.buf[..n])))))
                }
            }
        }
    }
}

struct BodyReader {
    body: Incoming,
    pending: Bytes,
}

impl AsyncRead for BodyReader {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<std::io::Result<()>> {
        loop {
            if !self.pending.is_empty() {
                let n = self.pending.len().min(buf.remaining());
                let chunk = self.pending.split_to(n);
                buf.put_slice(&chunk);
                return Poll::Ready(Ok(()));
            }
            match Pin::new(&mut self.body).poll_frame(cx) {
                Poll::Pending => return Poll::Pending,
                Poll::Ready(None) => return Poll::Ready(Ok(())),
                Poll::Ready(Some(Err(e))) => return Poll::Ready(Err(std::io::Error::other(e))),
                Poll::Ready(Some(Ok(frame))) => {
                    if let Ok(data) = frame.into_data() {
                        self.pending = data;
                    }
                }
            }
        }
    }
}

pub struct Provider(Arc<ProviderInner>);

struct ProviderInner {
    connector: tokio_rustls::TlsConnector,
    sender: tokio::sync::Mutex<Option<Sender>>,
}

impl Provider {
    pub fn new(roots: rustls::RootCertStore) -> Provider {
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let mut config = rustls::ClientConfig::builder_with_provider(provider)
            .with_protocol_versions(&[&rustls::version::TLS13, &rustls::version::TLS12])
            .expect("TLS versions")
            .with_root_certificates(roots)
            .with_no_client_auth();
        config.alpn_protocols = vec![b"http/1.1".to_vec()];
        Provider(Arc::new(ProviderInner { connector: tokio_rustls::TlsConnector::from(Arc::new(config)), sender: tokio::sync::Mutex::new(None) }))
    }
}

impl ProviderInner {
    async fn connect(&self) -> Result<Sender, SpeedError> {
        let tcp = tokio::time::timeout(Duration::from_secs(10), tokio::net::TcpStream::connect((SPEEDTEST_HOST, 443)))
            .await
            .map_err(|_| SpeedError::other("dial tcp: i/o timeout"))?
            .map_err(|e| SpeedError::other(format!("dial tcp {SPEEDTEST_HOST}:443: {}", crate::util::os_msg(&e))))?;
        let name = rustls::pki_types::ServerName::try_from(SPEEDTEST_HOST).map_err(|e| SpeedError::other(e.to_string()))?;
        let tls = tokio::time::timeout(Duration::from_secs(10), self.connector.connect(name, tcp)).await.map_err(|_| SpeedError::other("TLS handshake timeout"))?.map_err(|e| {
            let text = e.to_string();
            let trust = text.contains("UnknownIssuer") || text.contains("invalid peer certificate") || text.contains("NotValidForName");
            SpeedError { trust, msg: format!("tls: {text}") }
        })?;
        let (sender, conn) = hyper::client::conn::http1::handshake::<_, ReaderBody>(hyper_util::rt::TokioIo::new(tls)).await.map_err(|e| SpeedError::other(e.to_string()))?;
        tokio::spawn(async move {
            let _ = conn.await;
        });
        Ok(sender)
    }
}

impl Transport for Provider {
    fn send(&self, method: &'static str, path: String, upload: Option<UploadBody>) -> BoxFuture<Result<SpeedResponse, SpeedError>> {
        let this = self.0.clone();
        Box::pin(async move {
            let mut guard = this.sender.lock().await;
            if guard.as_ref().is_none_or(|s| s.is_closed()) {
                *guard = Some(this.connect().await?);
            }
            let sender = guard.as_mut().unwrap();
            let mut builder = hyper::Request::builder().method(method).uri(path).header("host", SPEEDTEST_HOST).header("cache-control", "no-store").header("user-agent", format!("OpenStick-Console/{VERSION}"));
            let body = match upload {
                Some((reader, size)) => {
                    builder = builder.header("content-length", size.to_string()).header("content-type", "application/octet-stream");
                    ReaderBody { reader, buf: Vec::new() }
                }
                None => ReaderBody { reader: Box::new(tokio::io::empty()), buf: Vec::new() },
            };
            let request = builder.body(body).map_err(|e| SpeedError::other(e.to_string()))?;
            let response = sender.send_request(request).await.map_err(|e| {
                *guard = None;
                SpeedError::other(e.to_string())
            })?;
            let status = response.status().as_u16();
            if response.status().is_redirection() {
                return Err(SpeedError::other("speed test endpoint redirected unexpectedly"));
            }
            Ok(SpeedResponse { status, body: Box::new(BodyReader { body: response.into_body(), pending: Bytes::new() }) })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Clone, Copy, PartialEq)]
    enum Mode {
        Ok,
        Network,
        Status,
        Truncated,
        EarlyUpload,
    }

    struct Fake {
        mode: Mode,
        calls: Mutex<u32>,
    }

    struct Zeros(u64);
    impl AsyncRead for Zeros {
        fn poll_read(mut self: Pin<&mut Self>, _: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<std::io::Result<()>> {
            let n = (buf.remaining() as u64).min(self.0) as usize;
            buf.initialize_unfilled_to(n).fill(0);
            buf.advance(n);
            self.0 -= n as u64;
            Poll::Ready(Ok(()))
        }
    }

    impl Transport for Fake {
        fn send(&self, method: &'static str, path: String, upload: Option<UploadBody>) -> BoxFuture<Result<SpeedResponse, SpeedError>> {
            *self.calls.lock().unwrap() += 1;
            let mode = self.mode;
            Box::pin(async move {
                if mode == Mode::Network {
                    return Err(SpeedError::other("offline"));
                }
                let status = if mode == Mode::Status { 503 } else { 200 };
                let mut body: Box<dyn AsyncRead + Send + Unpin> = Box::new(tokio::io::empty());
                let is_download = path.starts_with("/__down") && !path.ends_with("bytes=0");
                if mode == Mode::Ok && is_download || mode == Mode::EarlyUpload && is_download {
                    body = Box::new(Zeros(DOWNLOAD_SIZE));
                }
                if path == "/__up" {
                    assert_eq!(method, "POST");
                    let (mut reader, size) = upload.expect("upload body");
                    assert_eq!(size, UPLOAD_SIZE, "upload is not fixed size");
                    if mode == Mode::Ok {
                        let n = drain(&mut *reader, u64::MAX).await.unwrap();
                        assert_eq!(n, UPLOAD_SIZE);
                    }
                }
                Ok(SpeedResponse { status, body })
            })
        }
    }

    #[tokio::test(flavor = "current_thread")]
    async fn measurements() {
        let fake = Fake { mode: Mode::Ok, calls: Mutex::new(0) };
        let r = measure_speedtest(&fake, &Out::new(4096)).await.unwrap();
        assert_eq!(*fake.calls.lock().unwrap(), 5);
        assert!(r.download == DOWNLOAD_SIZE as i64 && r.upload == UPLOAD_SIZE as i64);
        assert!(r.download_mbps > 0.0 && r.upload_mbps > 0.0 && r.latency_ms > 0.0 && r.time.secs > 0);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn failures_do_not_publish_results() {
        for mode in [Mode::Network, Mode::Status, Mode::Truncated, Mode::EarlyUpload] {
            let fake = Fake { mode, calls: Mutex::new(0) };
            assert!(measure_speedtest(&fake, &Out::new(4096)).await.is_err(), "published successful result after provider failure");
        }
    }

    #[tokio::test]
    async fn requires_confirmation_and_authentication() {
        let app = crate::test_support::test_app();
        let resp = crate::http::handle_request(&app, Rq::test("GET", "/api/speedtest", b"")).await;
        assert_eq!(resp.status().as_u16(), 401, "speed test status exposed without authentication");
        let rq = Rq::test("POST", "/api/action", br#"{"action":"speedtest.run","params":{}}"#);
        let resp = crate::actions::action(&app, rq).await;
        assert_eq!(resp.status().as_u16(), 400, "speed test started without explicit data-usage confirmation");
    }

    #[tokio::test]
    async fn only_one_speedtest_job() {
        let app = crate::test_support::test_app();
        let (started_tx, started_rx) = tokio::sync::oneshot::channel::<()>();
        let (finish_tx, finish_rx) = tokio::sync::oneshot::channel::<()>();
        let id = app
            .start_job("speedtest.run", vec![crate::exec::Step::func("test", move |_| async move {
                let _ = started_tx.send(());
                let _ = finish_rx.await;
                Ok(())
            })])
            .unwrap();
        started_rx.await.unwrap();
        assert!(app.start_job("speedtest.run", vec![]).is_err(), "allowed concurrent speed tests");
        let _ = finish_tx.send(());
        crate::test_support::wait_job(&app, &id).await;
    }

    #[test]
    fn trust_errors_have_recovery_advice() {
        let explained = explain_speedtest_tls(SpeedError { trust: true, msg: "x509: unknown authority".into() });
        assert!(explained.contains("ca-certificates") && explained.contains("restart") && explained.contains("x509: unknown authority"));
        assert_eq!(explain_speedtest_tls(SpeedError::other("offline")), "offline");
    }
}
