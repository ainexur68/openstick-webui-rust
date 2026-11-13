//! v2rayA proxy support (v2raya*.go).
//!
//! The proxy is strictly on demand: nothing here starts a task, timer or poll
//! at startup. State is read from disk and systemd only when a request asks
//! for it, and the core runs only while `openstick-v2raya.service` is active.
//!
//! * `links`: share link and subscription parsing (`v2raya_links.go`)
//! * `config`: core configuration and routing rules (`v2raya_config.go`)
//! * `net`: nftables, policy route and the `v2raya-net` subcommand (`v2raya_net.go`)
//! * `mark`: SO_MARK for the console's own sockets (`v2raya_mark_*.go`)
//! * `fetch`: small HTTP client for subscriptions and geodata

pub mod config;
mod fetch;
pub mod links;
mod mark;
pub mod net;

use crate::actions::{set_clock_steps, ActionRequest, Plan, ERR_UNKNOWN_ACTION};
use crate::app::App;
use crate::exec::{command, output, run, Cancel, JobCtx, Out, Step};
use crate::http::{fail, respond, Resp, Rq};
use crate::util::{atomic_write, clean_lines, join_path, parse_rfc3339, path_err, read_text, Time};
use config::{build_proxy_config, normalize_rule, BuildOptions, Rule, Settings};
use links::{go_quote, parse_link_list, parse_subscription, split_list, v2raya_id, Node};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

pub const UNIT: &str = "openstick-v2raya.service";
const DEFAULT_CORE: &str = "/usr/local/bin/v2raya_core";
const DEFAULT_UNIT_PATH: &str = "/etc/systemd/system/openstick-v2raya.service";
const SUBSCRIPTION_AGENT: &str = "v2rayN/6.0 OpenStickConsole";

/// Serializes every read-modify-write of nodes.json and settings.json.
static STORE_MU: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[cfg(test)]
thread_local! {
    static CORE_OVERRIDE: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

fn core_path() -> String {
    #[cfg(test)]
    if let Some(p) = CORE_OVERRIDE.with(|c| c.borrow().clone()) {
        return p;
    }
    DEFAULT_CORE.into()
}

fn unit_path() -> String {
    #[cfg(test)]
    if let Ok(p) = std::env::var("OPENSTICK_V2RAYA_TEST_UNIT_PATH") {
        return p;
    }
    DEFAULT_UNIT_PATH.into()
}

// ---------------------------------------------------------------------------
// Go compatible JSON
// ---------------------------------------------------------------------------

/// Go's encoder escapes `<`, `>`, `&`, U+2028 and U+2029 inside strings.
/// None of these characters can occur outside a string in JSON output, so a
/// plain replacement on the encoded text is safe.
fn go_escape(s: String) -> String {
    if !s.contains(['<', '>', '&', '\u{2028}', '\u{2029}']) {
        return s;
    }
    s.replace('<', "\\u003c").replace('>', "\\u003e").replace('&', "\\u0026").replace('\u{2028}', "\\u2028").replace('\u{2029}', "\\u2029")
}

/// Whole numbers print without a fraction in Go (`float64` 443 is `443`).
fn normalize_numbers(v: &mut Value) {
    match v {
        Value::Number(n) => {
            if let Some(f) = n.as_f64() {
                if n.is_f64() && f.fract() == 0.0 && f.abs() < 1e15 {
                    *v = Value::from(f as i64);
                }
            }
        }
        Value::Array(a) => a.iter_mut().for_each(normalize_numbers),
        Value::Object(m) => m.values_mut().for_each(normalize_numbers),
        _ => {}
    }
}

/// `json.Marshal`.
pub fn go_compact(v: &Value) -> String {
    let mut v = v.clone();
    normalize_numbers(&mut v);
    go_escape(serde_json::to_string(&v).unwrap_or_default())
}

/// `json.MarshalIndent(v, "", " ")`.
fn go_pretty<T: Serialize>(v: &T) -> Vec<u8> {
    let mut buf = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(b" ");
    let mut ser = serde_json::Serializer::with_formatter(&mut buf, formatter);
    let _ = v.serialize(&mut ser);
    go_escape(String::from_utf8_lossy(&buf).into_owned()).into_bytes()
}

// ---------------------------------------------------------------------------
// Store
// ---------------------------------------------------------------------------

const ZERO_SECS: i64 = -62135596800;

/// `time.Time` of a subscription. The zero time and the UTC offset of a value
/// read from disk print as Go prints them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StoreTime {
    pub time: Time,
    /// Offset in seconds of the text this value was read from.
    pub offset: Option<i64>,
}

impl StoreTime {
    fn now() -> StoreTime {
        StoreTime { time: Time::now(), offset: None }
    }
}

impl Default for StoreTime {
    fn default() -> StoreTime {
        StoreTime { time: Time { secs: ZERO_SECS, nanos: 0 }, offset: Some(0) }
    }
}

fn format_offset(t: Time, off: i64) -> String {
    let secs = t.secs + off;
    let (y, mo, d) = crate::util::civil_from_days(secs.div_euclid(86400));
    let rem = secs.rem_euclid(86400);
    let mut out = format!("{y:04}-{mo:02}-{d:02}T{:02}:{:02}:{:02}", rem / 3600, rem % 3600 / 60, rem % 60);
    if t.nanos != 0 {
        out.push('.');
        out.push_str(format!("{:09}", t.nanos).trim_end_matches('0'));
    }
    if off == 0 {
        out.push('Z');
    } else {
        let a = off.abs();
        out.push_str(&format!("{}{:02}:{:02}", if off < 0 { '-' } else { '+' }, a / 3600, a % 3600 / 60));
    }
    out
}

fn text_offset(text: &str) -> Option<i64> {
    if text.ends_with('Z') || text.ends_with('z') {
        return Some(0);
    }
    let b = text.as_bytes();
    if b.len() > 6 && (b[b.len() - 6] == b'+' || b[b.len() - 6] == b'-') {
        let hh: i64 = text.get(b.len() - 5..b.len() - 3)?.parse().ok()?;
        let mm: i64 = text.get(b.len() - 2..)?.parse().ok()?;
        let v = hh * 3600 + mm * 60;
        return Some(if b[b.len() - 6] == b'-' { -v } else { v });
    }
    None
}

impl Serialize for StoreTime {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self.offset {
            Some(off) => s.serialize_str(&format_offset(self.time, off)),
            None => self.time.serialize(s),
        }
    }
}

impl<'de> Deserialize<'de> for StoreTime {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = Option::<String>::deserialize(d)?;
        match text {
            None => Ok(StoreTime::default()),
            Some(t) => parse_rfc3339(&t).map(|time| StoreTime { time, offset: text_offset(&t) }).ok_or_else(|| serde::de::Error::custom("invalid time")),
        }
    }
}

fn null_string<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(Option::<String>::deserialize(d)?.unwrap_or_default())
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Sub {
    #[serde(default, deserialize_with = "null_string")]
    pub id: String,
    #[serde(default, deserialize_with = "null_string")]
    pub name: String,
    #[serde(default, deserialize_with = "null_string")]
    pub url: String,
    #[serde(default)]
    pub updated: StoreTime,
    #[serde(default)]
    pub count: i64,
    #[serde(default, skip_serializing_if = "String::is_empty", deserialize_with = "null_string")]
    pub error: String,
}

fn null_if_empty<T: Serialize, S: Serializer>(v: &[T], s: S) -> Result<S::Ok, S::Error> {
    if v.is_empty() {
        s.serialize_none()
    } else {
        v.serialize(s)
    }
}

fn vec_or_null<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Vec<T>, D::Error> {
    Ok(Option::<Vec<T>>::deserialize(d)?.unwrap_or_default())
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Store {
    #[serde(default, serialize_with = "null_if_empty", deserialize_with = "vec_or_null")]
    pub nodes: Vec<Node>,
    #[serde(default, serialize_with = "null_if_empty", deserialize_with = "vec_or_null")]
    pub subs: Vec<Sub>,
}

impl Store {
    fn find(&self, id: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }
}

fn dir(app: &App) -> PathBuf {
    app.state.join("v2raya")
}

fn load(app: &App) -> (Store, Settings) {
    let store: Store = std::fs::read(dir(app).join("nodes.json")).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default();
    let mut settings: Settings = std::fs::read(dir(app).join("settings.json")).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default();
    if settings.mode != "global" {
        settings.mode = "rules".into();
    }
    (store, settings)
}

fn mkdir_private(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(path).map_err(|e| path_err("mkdir", &path.to_string_lossy(), &e))
}

fn save_store(app: &App, store: &Store) -> Result<(), String> {
    mkdir_private(&dir(app))?;
    atomic_write(dir(app).join("nodes.json"), &go_pretty(store), 0o600).map_err(|e| e.to_string())
}

fn save_settings(app: &App, settings: &Settings) -> Result<(), String> {
    mkdir_private(&dir(app))?;
    atomic_write(dir(app).join("settings.json"), &go_pretty(settings), 0o600).map_err(|e| e.to_string())
}

fn geo_present(app: &App) -> bool {
    ["geoip.dat", "geosite.dat"].iter().all(|f| std::fs::metadata(dir(app).join("assets").join(f)).is_ok())
}

/// The carrier resolvers, used for names that must be resolved locally while
/// ignoring the stick's own dnsmasq instances.
async fn direct_dns() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in clean_lines(&output("nmcli", &["-t", "-f", "IP4.DNS", "device", "show"]).await) {
        let f = crate::monitor::split_nm(&line);
        let Some(last) = f.last() else { continue };
        let Ok(ip) = last.parse::<std::net::IpAddr>() else { continue };
        let v4 = match ip {
            std::net::IpAddr::V4(a) => a,
            std::net::IpAddr::V6(a) => match a.to_ipv4_mapped() {
                Some(m) => m,
                None => continue,
            },
        };
        let text = v4.to_string();
        if v4.is_loopback() || out.contains(&text) || text.starts_with("192.168.4.") || text.starts_with("192.168.5.") {
            continue;
        }
        out.push(text);
    }
    out.truncate(2);
    out
}

fn last_lines(s: &str, n: usize) -> String {
    let lines = clean_lines(s);
    let from = lines.len().saturating_sub(n);
    lines[from..].join("\n")
}

/// Runs the core binary with the geodata environment; combined output is
/// capped at 64 KiB.
async fn core_command(app: &App, cancel: &Cancel, timeout: Duration, args: &[&str]) -> (String, Result<(), String>) {
    use std::io::Read;
    use std::process::Stdio;
    let path = core_path();
    let assets = dir(app).join("assets");
    let (rd, wr) = match std::io::pipe() {
        Ok(p) => p,
        Err(e) => return (String::new(), Err(e.to_string())),
    };
    let wr2 = match wr.try_clone() {
        Ok(w) => w,
        Err(e) => return (String::new(), Err(e.to_string())),
    };
    let mut cmd = tokio::process::Command::new(&path);
    cmd.args(args).env("XRAY_LOCATION_ASSET", &assets).env("V2RAY_LOCATION_ASSET", &assets).stdin(Stdio::null()).stdout(Stdio::from(wr)).stderr(Stdio::from(wr2)).kill_on_drop(true);
    let spawned = cmd.spawn();
    drop(cmd);
    let mut child = match spawned {
        Ok(c) => c,
        Err(e) => return (String::new(), Err(format!("fork/exec {path}: {}", crate::util::os_msg(&e)))),
    };
    let sink = Out::new(64 << 10);
    let writer = sink.clone();
    let reader = tokio::task::spawn_blocking(move || {
        let mut rd = rd;
        let mut buf = [0u8; 4096];
        loop {
            match rd.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => writer.write(&buf[..n]),
            }
        }
    });
    let status: Result<(), String> = tokio::select! {
        r = child.wait() => match r {
            Ok(s) if s.success() => Ok(()),
            Ok(s) => Err(format!("exit status {}", s.code().unwrap_or(-1))),
            Err(e) => Err(e.to_string()),
        },
        _ = cancel.cancelled() => { let _ = child.start_kill(); let _ = child.wait().await; Err("context canceled".into()) }
        _ = tokio::time::sleep(timeout) => { let _ = child.start_kill(); let _ = child.wait().await; Err("context deadline exceeded".into()) }
    };
    let _ = tokio::time::timeout(Duration::from_secs(2), reader).await;
    (sink.text(), status)
}

/// Generates the core config for the active node, validates it with
/// `run -test` and only then swaps it in, keeping the previous file as .bak.
async fn write_config(app: &App, ctx: &JobCtx) -> Result<(), String> {
    let core = core_path();
    if std::fs::metadata(&core).is_err() {
        return Err(format!("the core is not installed at {core}"));
    }
    let (store, settings) = load(app);
    let cfg = build_proxy_config(&settings, store.find(&settings.active), &BuildOptions { geo: geo_present(app), direct_dns: direct_dns().await })?;
    let data = go_pretty(&cfg);
    let d = dir(app);
    mkdir_private(&d.join("assets"))?;
    let candidate = d.join("config.candidate.json");
    atomic_write(&candidate, &data, 0o600).map_err(|e| e.to_string())?;
    let (out, res) = core_command(app, &ctx.cancel, Duration::from_secs(30), &["run", "-test", "-c", &candidate.to_string_lossy()]).await;
    let _ = std::fs::remove_file(&candidate);
    if res.is_err() {
        return Err(format!("the core rejected the generated configuration, nothing was changed:\n{}", last_lines(&out, 6)));
    }
    let path = d.join("config.json");
    if let Ok(old) = std::fs::read(&path) {
        let _ = atomic_write(d.join("config.json.bak"), &old, 0o600);
    }
    atomic_write(&path, &data, 0o600).map_err(|e| e.to_string())?;
    ctx.out.write_str("Configuration validated and written\n");
    Ok(())
}

pub fn unit_text(exe: &str, state: &str) -> String {
    let env = match std::env::var("OPENSTICK_V2RAYA_LAN_IFACES") {
        Ok(v) if !v.is_empty() => format!("Environment=OPENSTICK_V2RAYA_LAN_IFACES={v}\n"),
        _ => String::new(),
    };
    let assets = join_path(&[state, "v2raya", "assets"]);
    let core = core_path();
    format!(
        "[Unit]\n\
Description=OpenStick transparent proxy (v2raya_core)\n\
After=network.target NetworkManager.service\n\
\n\
[Service]\n\
Type=simple\n\
User=root\n\
Environment=GOMEMLIMIT=40MiB\n\
Environment=XRAY_LOCATION_ASSET={assets}\n\
Environment=V2RAY_LOCATION_ASSET={assets}\n\
{env}ExecStart={core} run -c {state}/v2raya/config.json\n\
ExecStartPost={exe} v2raya-net up --state {state}\n\
ExecStopPost=-{exe} v2raya-net down --state {state}\n\
MemoryMax=96M\n\
LimitNOFILE=65536\n\
Restart=on-failure\n\
RestartSec=3\n\
TimeoutStartSec=30\n\
SyslogIdentifier=openstick-v2raya\n\
\n\
[Install]\n\
WantedBy=multi-user.target\n\
\n\
# Generated by OpenStick Console. Nothing starts this unit unless the user\n\
# presses Start or turns Autostart on on the v2rayA page.\n"
    )
}

/// Writes the unit if it is missing or out of date.
async fn ensure_unit(app: &App, ctx: &JobCtx) -> Result<(), String> {
    let exe = match std::env::var("OPENSTICK_V2RAYA_EXE") {
        Ok(v) if !v.is_empty() => v, // test hook
        _ => std::env::current_exe().map_err(|e| e.to_string())?.to_string_lossy().into_owned(),
    };
    let state = app.state.to_string_lossy().into_owned();
    let abs = if state.starts_with('/') { crate::util::clean_path(&state) } else { crate::util::clean_path(&format!("{}/{}", std::env::current_dir().map_err(|e| e.to_string())?.to_string_lossy(), state)) };
    let want = unit_text(&exe, &abs);
    let path = unit_path();
    if std::fs::read_to_string(&path).is_ok_and(|have| have == want) {
        return Ok(());
    }
    atomic_write(&path, want.as_bytes(), 0o644).map_err(|e| e.to_string())?;
    ctx.out.write_str(&format!("Wrote {path}\n"));
    let (out, res) = run("systemctl", &["daemon-reload"]).await;
    if res.is_err() {
        return Err(format!("daemon-reload: {out}"));
    }
    Ok(())
}

async fn openconnect_active() -> Vec<String> {
    let mut units = Vec::new();
    // A unit waiting in auto-restart after a crash is not running anything.
    for line in clean_lines(&output("systemctl", &["list-units", "openstick-openconnect@*.service", "--state=active,activating,reloading", "--no-legend", "--plain", "--no-pager"]).await) {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() > 3 && f[3] != "auto-restart" {
            units.push(f[0].to_string());
        }
    }
    units
}

async fn refuse_with_openconnect() -> Result<(), String> {
    let units = openconnect_active().await;
    if units.is_empty() {
        Ok(())
    } else {
        Err(format!("OpenConnect is active ({}). Stop it first: the proxy and OpenConnect cannot run together", units.join(", ")))
    }
}

async fn active() -> bool {
    output("systemctl", &["is-active", UNIT]).await == "active"
}

/// Regenerates the config and restarts the core, but only if it is running.
/// Changes made while stopped simply apply at the next start.
async fn reapply(app: &Arc<App>) -> Vec<Step> {
    if !active().await {
        return vec![];
    }
    let (a1, a2) = (app.clone(), app.clone());
    vec![Step::func("Validate configuration", move |ctx| async move { write_config(&a1, &ctx).await }), Step::func("Restart proxy", move |ctx| start_service(a2, "restart", ctx))]
}

async fn start_service(app: Arc<App>, verb: &'static str, ctx: JobCtx) -> Result<(), String> {
    let (out, res) = command(&ctx.cancel, None, "", "systemctl", &[verb, UNIT]).await;
    if res.is_ok() {
        ctx.out.write_str(&format!("Proxy {verb} done\n"));
        return Ok(());
    }
    ctx.out.write_str(&out);
    let journal = output("journalctl", &["-u", UNIT, "-n", "12", "--no-pager", "-o", "cat"]).await;
    ctx.out.write_str(&format!("{}\n", last_lines(&journal, 12)));
    // Roll back to the previous known good config and try once more.
    let cfg = dir(&app).join("config.json");
    if let Ok(old) = std::fs::read(dir(&app).join("config.json.bak")) {
        let _ = atomic_write(&cfg, &old, 0o600);
        if command(&ctx.cancel, None, "", "systemctl", &["restart", UNIT]).await.1.is_ok() {
            return Err("the new configuration failed to start; the previous configuration was restored and is running".into());
        }
    }
    Err("the proxy failed to start, see the log above. Network rules were removed, clients keep direct internet".into())
}

// ---------------------------------------------------------------------------
// Subscription and network helpers
// ---------------------------------------------------------------------------

async fn fetch_subscription(cancel: &Cancel, target: &str) -> Result<Vec<u8>, String> {
    match fetch::get_limited(cancel, fetch::Client::new(false), target, 8 << 20, SUBSCRIPTION_AGENT).await {
        Ok(d) => Ok(d),
        Err(e) => {
            if active().await {
                if let Ok(d) = fetch::get_limited(cancel, fetch::Client::new(true), target, 8 << 20, SUBSCRIPTION_AGENT).await {
                    return Ok(d);
                }
            }
            Err(format!("could not download the subscription (the stick needs internet access for this): {e}"))
        }
    }
}

fn valid_escapes(s: &str) -> bool {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            if i + 2 >= b.len() || !b[i + 1].is_ascii_hexdigit() || !b[i + 2].is_ascii_hexdigit() {
                return false;
            }
            i += 3;
        } else {
            i += 1;
        }
    }
    true
}

/// Approximates `url.Parse` acceptance for an absolute http(s) URL with a host.
fn http_url_ok(raw: &str) -> bool {
    if raw.bytes().any(|c| c < 0x20 || c == 0x7f) {
        return false;
    }
    let Some((scheme, rest)) = raw.split_once(':') else { return false };
    if !matches!(scheme.to_lowercase().as_str(), "http" | "https") {
        return false;
    }
    let Some(rest) = rest.strip_prefix("//") else { return false };
    let (before_frag, frag) = match rest.split_once('#') {
        Some((a, b)) => (a, Some(b)),
        None => (rest, None),
    };
    if frag.is_some_and(|f| !valid_escapes(f)) {
        return false;
    }
    let (location, _query) = before_frag.split_once('?').unwrap_or((before_frag, ""));
    let end = location.find('/').unwrap_or(location.len());
    let (authority, path) = location.split_at(end);
    if !valid_escapes(path) {
        return false;
    }
    let host_port = authority.rfind('@').map(|i| &authority[i + 1..]).unwrap_or(authority);
    let (host, port) = if let Some(stripped) = host_port.strip_prefix('[') {
        match stripped.find(']') {
            Some(i) => (&host_port[..i + 2], &stripped[i + 1..]),
            None => return false,
        }
    } else {
        match host_port.rfind(':') {
            Some(i) => (&host_port[..i], &host_port[i..]),
            None => (host_port, ""),
        }
    };
    if !(port.is_empty() || (port.starts_with(':') && port[1..].bytes().all(|c| c.is_ascii_digit()))) {
        return false;
    }
    if host.is_empty() || !valid_escapes(host) {
        return false;
    }
    // Go refuses escapes of ASCII characters in a host name, except %25.
    let hb = host.as_bytes();
    if (0..hb.len()).any(|i| hb[i] == b'%' && (hb[i + 1] as char).to_digit(16).is_some_and(|d| d < 8) && &host[i..i + 3] != "%25") {
        return false;
    }
    host.bytes().all(|c| c >= 0x80 || c == b'%' || c.is_ascii_alphanumeric() || b"-._~!$&'()*+,;=:[]<>\"".contains(&c))
}

/// Accepts http(s) URLs and `sub://` base64 wrapped URLs.
pub fn normalize_subscription_url(raw: &str) -> Result<String, String> {
    let mut raw = raw.trim().to_string();
    if let Some(payload) = raw.strip_prefix("sub://") {
        let payload = payload.split('#').next().unwrap_or("");
        let b = links::b64decode(payload).map_err(|_| "invalid sub:// link".to_string())?;
        raw = links::lossy(&b).trim().to_string();
    }
    if !http_url_ok(&raw) {
        return Err("subscription URL must be http, https or a sub:// link".into());
    }
    Ok(raw)
}

/// Replaces the nodes of one source with fresh ones, keeping the user's per
/// node choices (native TLS toggle, raw edits, latency).
pub fn merge_nodes(existing: Vec<Node>, sub: &str, fresh: Vec<Node>) -> Vec<Node> {
    let mut old: std::collections::HashMap<String, Node> = std::collections::HashMap::new();
    let mut kept: Vec<Node> = Vec::new();
    for n in existing {
        // Pasted links are only ever added to. A subscription owns its nodes
        // and replaces them on refresh.
        if n.sub == sub && !sub.is_empty() {
            old.insert(n.id.clone(), n);
        } else {
            kept.push(n);
        }
    }
    let mut seen: std::collections::HashSet<String> = kept.iter().map(|n| n.id.clone()).collect();
    for mut n in fresh {
        if seen.contains(&n.id) {
            continue;
        }
        seen.insert(n.id.clone());
        if let Some(prev) = old.get(&n.id).filter(|_| !sub.is_empty()) {
            if prev.edited {
                n = prev.clone();
            } else {
                n.native_tls = prev.native_tls;
                n.latency = prev.latency;
            }
        }
        n.sub = sub.to_string();
        kept.push(n);
    }
    kept
}

async fn import(app: &App, out: &Out, sub: &str, nodes: Vec<Node>, problems: &[String]) -> Result<(), String> {
    let _guard = STORE_MU.lock().await;
    let (mut store, mut settings) = load(app);
    let unsupported = nodes.iter().filter(|n| !n.unsupported.is_empty()).count();
    let count = nodes.len();
    store.nodes = merge_nodes(std::mem::take(&mut store.nodes), sub, nodes);
    if !settings.active.is_empty() && store.find(&settings.active).is_none() {
        settings.active.clear();
        let _ = save_settings(app, &settings);
        out.write_str("The previously active node is no longer present, pick a new one\n");
    }
    out.write_str(&format!("Imported {count} nodes ({unsupported} cannot be used on this core)\n"));
    for p in problems {
        out.write_str(&format!("Skipped: {p}\n"));
    }
    save_store(app, &store)
}

async fn refresh_sub(app: &App, ctx: &JobCtx, id: &str) -> Result<(), String> {
    let (target, name) = {
        let _guard = STORE_MU.lock().await;
        let (store, _) = load(app);
        match store.subs.iter().find(|s| s.id == id) {
            Some(s) => (s.url.clone(), s.name.clone()),
            None => return Err("unknown subscription".into()),
        }
    };
    async fn record(app: &App, id: &str, count: i64, err: Option<&str>) {
        let _guard = STORE_MU.lock().await;
        let (mut st, _) = load(app);
        for s in st.subs.iter_mut().filter(|s| s.id == id) {
            s.error = err.unwrap_or("").to_string();
            if err.is_none() {
                s.updated = StoreTime::now();
                s.count = count;
            }
        }
        let _ = save_store(app, &st);
    }
    ctx.out.write_str(&format!("Fetching {name}\n"));
    let body = match fetch_subscription(&ctx.cancel, &target).await {
        Ok(b) => b,
        Err(e) => {
            record(app, id, 0, Some(&e)).await;
            return Err(e);
        }
    };
    let (nodes, problems) = match parse_subscription(&body) {
        Ok(v) => v,
        Err((_, e)) => {
            record(app, id, 0, Some(&e)).await;
            return Err(e);
        }
    };
    let count = nodes.len() as i64;
    import(app, &ctx.out, id, nodes, &problems).await?;
    record(app, id, count, None).await;
    Ok(())
}

fn udp_protocol(n: &Node) -> bool {
    matches!(n.protocol.as_str(), "hysteria" | "hysteria2" | "tuic" | "juicity" | "wireguard") || n.transport == "kcp"
}

/// Opens a TCP connection to each node's server from the stick. UDP based
/// protocols cannot be measured this way and are skipped.
async fn latency(app: &App, ctx: &JobCtx, ids: std::collections::HashSet<String>) -> Result<(), String> {
    let store = {
        let _guard = STORE_MU.lock().await;
        load(app).0
    };
    let targets: Vec<(String, String, i64)> = store.nodes.iter().filter(|n| (ids.is_empty() || ids.contains(&n.id)) && n.unsupported.is_empty() && !udp_protocol(n)).map(|n| (n.id.clone(), n.server.clone(), n.port)).collect();
    if targets.is_empty() {
        return Err("no TCP based nodes to test (Hysteria2, TUIC, Juicity and WireGuard use UDP)".into());
    }
    let sem = Arc::new(tokio::sync::Semaphore::new(8));
    let mut set = tokio::task::JoinSet::new();
    for (id, server, port) in targets.iter().cloned() {
        let sem = sem.clone();
        let cancel = ctx.cancel.clone();
        set.spawn(async move {
            let Ok(_permit) = sem.acquire_owned().await else { return (id, -1i64) };
            let start = std::time::Instant::now();
            let dial = fetch::dial_marked(&server, port.clamp(0, 65535) as u16, Duration::from_secs(4));
            let ok = tokio::select! {
                r = dial => r.is_ok(),
                _ = cancel.cancelled() => false,
            };
            if !ok {
                return (id, -1);
            }
            (id, (start.elapsed().as_millis() as i64).max(1))
        });
    }
    let mut by_id: std::collections::HashMap<String, i64> = std::collections::HashMap::new();
    while let Some(r) = set.join_next().await {
        if let Ok((id, ms)) = r {
            by_id.insert(id, ms);
        }
    }
    let _guard = STORE_MU.lock().await;
    let (mut store, _) = load(app);
    let mut ok = 0;
    for n in store.nodes.iter_mut() {
        if let Some(ms) = by_id.get(&n.id) {
            n.latency = *ms;
            if *ms > 0 {
                ok += 1;
            }
        }
    }
    ctx.out.write_str(&format!("{ok} of {} nodes answered\n", targets.len()));
    save_store(app, &store)
}

async fn geodata(app: &App, ctx: &JobCtx) -> Result<(), String> {
    if !active().await {
        return Err("start the proxy first: the files are downloaded through it".into());
    }
    let d = dir(app).join("assets");
    mkdir_private(&d)?;
    let mut client = fetch::Client::new(true);
    client.timeout = Duration::from_secs(600);
    for name in ["geoip.dat", "geosite.dat"] {
        ctx.out.write_str(&format!("Downloading {name}\n"));
        let url = format!("https://github.com/Loyalsoldier/v2ray-rules-dat/releases/latest/download/{name}");
        let data = fetch::get_limited(&ctx.cancel, client, &url, 64 << 20, "OpenStickConsole").await.map_err(|e| format!("{name}: {e}"))?;
        if data.len() < 100 << 10 {
            return Err(format!("{name} looks too small to be valid"));
        }
        atomic_write(d.join(name), &data, 0o644).map_err(|e| e.to_string())?;
    }
    ctx.out.write_str("Done. Restart the proxy to load the files.\n");
    Ok(())
}

// ---------------------------------------------------------------------------
// Actions
// ---------------------------------------------------------------------------

fn valid_node_id(s: &str) -> bool {
    (4..=32).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

fn unknown_action() -> String {
    ERR_UNKNOWN_ACTION.into()
}

/// `v2raya.*` actions (called from `actions::plan`).
pub async fn action(app: &Arc<App>, request: &ActionRequest) -> Plan {
    let p = |k: &str| request.p(k);
    match request.action.as_str() {
        "v2raya.import" => {
            if p("links").trim().is_empty() {
                return Err("paste at least one share link".into());
            }
            let (nodes, problems) = parse_link_list(p("links"));
            if nodes.is_empty() {
                return Err(format!("no valid share links found: {}", problems.join("; ")));
            }
            let app = app.clone();
            Ok(vec![Step::func("Import nodes", move |ctx| async move { import(&app, &ctx.out, "", nodes, &problems).await })])
        }
        "v2raya.sub.add" => {
            let target = normalize_subscription_url(p("url"))?;
            let mut name = p("name").trim().to_string();
            if name.is_empty() {
                name = "Subscription".into();
            }
            if name.len() > 60 {
                return Err("name is too long".into());
            }
            let id = v2raya_id(&target);
            {
                let _guard = STORE_MU.lock().await;
                let (mut store, _) = load(app);
                if store.subs.iter().any(|s| s.id == id) {
                    return Err("this subscription is already added".into());
                }
                store.subs.push(Sub { id: id.clone(), name, url: target, ..Default::default() });
                save_store(app, &store)?;
            }
            let app = app.clone();
            Ok(vec![Step::func("Fetch subscription", move |ctx| async move { refresh_sub(&app, &ctx, &id).await })])
        }
        "v2raya.sub.refresh" => {
            let id = p("id").to_string();
            if !valid_node_id(&id) {
                return Err("invalid subscription".into());
            }
            let app = app.clone();
            Ok(vec![Step::func("Refresh subscription", move |ctx| async move { refresh_sub(&app, &ctx, &id).await })])
        }
        "v2raya.sub.delete" => {
            let _guard = STORE_MU.lock().await;
            let (mut store, mut settings) = load(app);
            let before = store.subs.len();
            store.subs.retain(|s| s.id != p("id"));
            if store.subs.len() == before {
                return Err("unknown subscription".into());
            }
            store.nodes.retain(|n| n.sub != p("id"));
            if !settings.active.is_empty() && store.find(&settings.active).is_none() {
                settings.active.clear();
                let _ = save_settings(app, &settings);
            }
            save_store(app, &store)?;
            Ok(vec![])
        }
        "v2raya.node.select" | "v2raya.node.delete" | "v2raya.node.native" | "v2raya.node.edit" => node_action(app, request).await,
        "v2raya.settings" => {
            let _guard = STORE_MU.lock().await;
            let (_, mut settings) = load(app);
            if !matches!(p("mode"), "global" | "rules") {
                return Err("mode must be global or rules".into());
            }
            let raw = if p("rules").is_empty() { "[]" } else { p("rules") };
            let rules: Option<Vec<Rule>> = serde_json::from_str::<Value>(raw).ok().and_then(|v| match v {
                Value::Null => Some(None),
                Value::Array(_) => serde_json::from_value::<RulesIn>(v).ok().map(|r| Some(r.0)),
                _ => None,
            }).ok_or("rules must be a JSON list of at most 100 entries")?;
            if rules.as_ref().is_some_and(|r| r.len() > 100) {
                return Err("rules must be a JSON list of at most 100 entries".into());
            }
            for r in rules.iter().flatten() {
                normalize_rule(r, geo_present(app))?;
            }
            settings.mode = p("mode").into();
            settings.own_traffic = p("ownTraffic") == "true";
            settings.rules = rules;
            save_settings(app, &settings)?;
            drop(_guard);
            Ok(reapply(app).await)
        }
        "v2raya.test" => {
            let mut ids = std::collections::HashSet::new();
            for id in split_list(p("ids")) {
                if !valid_node_id(&id) {
                    return Err("invalid node id".into());
                }
                ids.insert(id);
            }
            let app = app.clone();
            Ok(vec![Step::func("Test node latency", move |ctx| async move { latency(&app, &ctx, ids).await })])
        }
        "v2raya.start" | "v2raya.restart" => {
            refuse_with_openconnect().await?;
            let (store, settings) = load(app);
            let node = store.find(&settings.active).ok_or("select a node first")?;
            if !node.unsupported.is_empty() {
                return Err(format!("the selected node cannot be used: {}", node.unsupported));
            }
            let verb: &'static str = if request.action == "v2raya.start" { "start" } else { "restart" };
            let (a1, a2, a3) = (app.clone(), app.clone(), app.clone());
            Ok(vec![
                Step::func("Write systemd unit", move |ctx| async move { ensure_unit(&a1, &ctx).await }),
                Step::func("Validate configuration", move |ctx| async move { write_config(&a2, &ctx).await }),
                Step::func("Apply network rules and start the core", move |ctx| start_service(a3, verb, ctx)),
            ])
        }
        "v2raya.stop" => Ok(vec![Step::cmd("systemctl", &["stop", UNIT])]),
        "v2raya.enable" => {
            refuse_with_openconnect().await?;
            let app = app.clone();
            Ok(vec![Step::func("Write systemd unit", move |ctx| async move { ensure_unit(&app, &ctx).await }), Step::cmd("systemctl", &["enable", UNIT])])
        }
        "v2raya.disable" => Ok(vec![Step::cmd("systemctl", &["disable", UNIT])]),
        "v2raya.geodata" => {
            let app = app.clone();
            Ok(vec![Step::func("Download geoip.dat and geosite.dat", move |ctx| async move { geodata(&app, &ctx).await })])
        }
        "v2raya.setclock" => set_clock_steps(p("epoch")),
        _ => Err(unknown_action()),
    }
}

/// `[]v2rayaRule` with null entries read as empty rules.
struct RulesIn(Vec<Rule>);

impl<'de> Deserialize<'de> for RulesIn {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let raw = Vec::<Option<Rule>>::deserialize(d)?;
        Ok(RulesIn(raw.into_iter().map(Option::unwrap_or_default).collect()))
    }
}

/// Go style description of a JSON decoding failure for `json.Unmarshal`.
fn json_error(e: &serde_json::Error, input: &str) -> String {
    if e.is_eof() {
        return "unexpected end of JSON input".into();
    }
    let offset = {
        let mut off = 0;
        for (i, line) in input.split_inclusive('\n').enumerate() {
            if i + 1 == e.line() {
                off += e.column().saturating_sub(1).min(line.len());
                break;
            }
            off += line.len();
        }
        off
    };
    match input.get(offset.saturating_sub(1)..).and_then(|s| s.chars().next()).or_else(|| input.chars().next()) {
        Some(c) => {
            let quoted = match c {
                '\'' => "'\\''".to_string(),
                '"' => "'\"'".to_string(),
                c => format!("'{}'", go_quote(&c.to_string()).trim_matches('"')),
            };
            format!("invalid character {quoted} looking for beginning of value")
        }
        None => e.to_string(),
    }
}

async fn node_action(app: &Arc<App>, request: &ActionRequest) -> Plan {
    let id = request.p("id");
    if !valid_node_id(id) {
        return Err("invalid node".into());
    }
    let _guard = STORE_MU.lock().await;
    let (mut store, mut settings) = load(app);
    let Some(index) = store.nodes.iter().position(|n| n.id == id) else { return Err("unknown node".into()) };
    let node = store.nodes[index].clone();
    match request.action.as_str() {
        "v2raya.node.select" => {
            if !node.unsupported.is_empty() {
                return Err(format!("this node cannot be used: {}", node.unsupported));
            }
            settings.active = node.id.clone();
            save_settings(app, &settings)?;
        }
        "v2raya.node.delete" => {
            store.nodes.retain(|n| n.id != node.id);
            if settings.active == node.id {
                if active().await {
                    return Err("this is the active node, stop the proxy or select another node first".into());
                }
                settings.active.clear();
                let _ = save_settings(app, &settings);
            }
            save_store(app, &store)?;
            return Ok(vec![]);
        }
        "v2raya.node.native" => {
            if node.security == "reality" {
                return Err("REALITY always needs a browser fingerprint".into());
            }
            let enabled = request.p("enabled") == "true";
            if !node.browser_fp && enabled {
                return Err("this node already uses native TLS".into());
            }
            store.nodes[index].native_tls = enabled;
            save_store(app, &store)?;
        }
        "v2raya.node.edit" => {
            let raw = request.p("outbound");
            let mut ob: Map<String, Value> = match serde_json::from_str::<Value>(raw) {
                Err(e) => return Err(format!("invalid JSON: {}", json_error(&e, raw))),
                Ok(Value::Object(m)) => m,
                Ok(Value::Null) => Map::new(),
                Ok(other) => {
                    let kind = match other {
                        Value::Array(_) => "array",
                        Value::String(_) => "string",
                        Value::Bool(_) => "bool",
                        _ => "number",
                    };
                    return Err(format!("invalid JSON: json: cannot unmarshal {kind} into Go value of type map[string]interface {{}}"));
                }
            };
            let protocol = ob.get("protocol").and_then(Value::as_str).unwrap_or("").to_string();
            if protocol.is_empty() {
                return Err("the outbound needs a \"protocol\"".into());
            }
            ob.remove("tag");
            let mut trial = node.clone();
            trial.outbound = Some(ob.clone());
            trial.unsupported.clear();
            let cfg = build_proxy_config(&settings, Some(&trial), &BuildOptions { geo: geo_present(app), direct_dns: vec![] })?;
            let file = dir(app).join("config.edit.json");
            mkdir_private(&dir(app))?;
            atomic_write(&file, go_compact(&cfg).as_bytes(), 0o600).map_err(|e| e.to_string())?;
            let (out, res) = core_command(app, &Cancel::new(), Duration::from_secs(30), &["run", "-test", "-c", &file.to_string_lossy()]).await;
            let _ = std::fs::remove_file(&file);
            if res.is_err() {
                return Err(format!("the core rejected this outbound:\n{}", last_lines(&out, 5)));
            }
            let n = &mut store.nodes[index];
            n.outbound = Some(ob);
            n.edited = true;
            n.unsupported.clear();
            n.protocol = protocol;
            save_store(app, &store)?;
        }
        _ => {}
    }
    if settings.active == node.id {
        drop(_guard);
        return Ok(reapply(app).await);
    }
    Ok(vec![])
}

// ---------------------------------------------------------------------------
// Status API
// ---------------------------------------------------------------------------

fn process_stats(pid: i64) -> (i64, i64) {
    let (mut rss, mut uptime) = (0, 0);
    for line in read_text(format!("/proc/{pid}/status")).split('\n') {
        if line.starts_with("VmRSS:") {
            rss = line.split_whitespace().nth(1).and_then(|v| v.parse().ok()).unwrap_or(0);
        }
    }
    let stat = read_text(format!("/proc/{pid}/stat"));
    if let Some(i) = stat.rfind(')') {
        let f: Vec<&str> = stat[i + 1..].split_whitespace().collect();
        if f.len() > 19 {
            let ticks: i64 = f[19].parse().unwrap_or(0);
            let up: f64 = read_text("/proc/uptime").split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(0.0);
            uptime = up as i64 - ticks / 100;
        }
    }
    (rss, uptime)
}

fn list_or_null(items: Vec<String>) -> Value {
    if items.is_empty() {
        Value::Null
    } else {
        json!(items)
    }
}

/// `GET /api/v2raya`.
pub async fn state(app: &Arc<App>, rq: Rq) -> Resp {
    let (store, settings) = load(app);
    let mut nodes: Vec<Node> = store.nodes.iter().cloned().map(|mut n| {
        n.outbound = None;
        n
    }).collect();
    nodes.sort_by(|a, b| a.name.cmp(&b.name));
    let is_active = active().await;
    let mut status = json!({"active": is_active, "enabled": output("systemctl", &["is-enabled", UNIT]).await == "enabled"});
    if is_active {
        let pid: i64 = output("systemctl", &["show", "-p", "MainPID", "--value", UNIT]).await.parse().unwrap_or(0);
        if pid > 0 {
            let (rss, up) = process_stats(pid);
            status["rssKiB"] = json!(rss);
            status["uptime"] = json!(up);
        }
    }
    let logs = if rq.query("logs") != "0" { output("journalctl", &["-u", UNIT, "-n", "100", "--no-pager", "-o", "short-iso"]).await } else { String::new() };
    let core_installed = std::fs::metadata(core_path()).is_ok();
    respond(&json!({
        "nodes": nodes,
        "subs": if store.subs.is_empty() { Value::Null } else { json!(store.subs) },
        "settings": settings,
        "status": status,
        "logs": logs,
        "coreInstalled": core_installed,
        "geodata": geo_present(app),
        "lan": list_or_null(net::lan_interfaces().await),
        "openconnect": list_or_null(openconnect_active().await),
        "clock": {"synchronized": output("timedatectl", &["show", "-p", "NTPSynchronized", "--value"]).await == "yes", "device": Time::now().secs},
    }))
}

/// `GET /api/v2raya/node`.
pub async fn node_get(app: &Arc<App>, rq: Rq) -> Resp {
    let (store, _) = load(app);
    match store.find(&rq.query("id")) {
        Some(n) => respond(&json!({"outbound": n.outbound})),
        None => fail(404, "Unknown node"),
    }
}

/// Hidden subcommand `openstick-webui v2raya-net ...` run by systemd around
/// the proxy core. Receives the arguments after the subcommand name and
/// returns the process exit code.
pub fn net(args: &[String]) -> i32 {
    net::run(args)
}

#[cfg(test)]
mod tests;
