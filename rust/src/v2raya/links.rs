//! Share link and subscription parsing (v2raya_links.go).
//!
//! The functions mirror the Go ones step by step (including their leniency)
//! so the same input produces the same node, id and outbound JSON.

use base64::alphabet;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

/// One importable outbound. `outbound` is the Xray outbound object exactly as
/// the core expects it, without tag or socket mark (added at generation time).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Node {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub protocol: String,
    #[serde(default)]
    pub server: String,
    #[serde(default)]
    pub port: i64,
    #[serde(default)]
    pub transport: String,
    #[serde(default)]
    pub security: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sub: String,
    #[serde(default, skip_serializing_if = "outbound_empty")]
    pub outbound: Option<Map<String, Value>>,
    #[serde(default, rename = "browserFingerprint")]
    pub browser_fp: bool,
    #[serde(default, rename = "nativeTLS")]
    pub native_tls: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unsupported: String,
    /// Milliseconds, -1 failed, 0 untested.
    #[serde(default)]
    pub latency: i64,
    #[serde(default, skip_serializing_if = "is_false")]
    pub edited: bool,
}

fn outbound_empty(v: &Option<Map<String, Value>>) -> bool {
    v.as_ref().is_none_or(|m| m.is_empty())
}
fn is_false(v: &bool) -> bool {
    !*v
}

/// Scheme independent form of a share link or Clash entry. `q` uses the
/// parameter names of the XTLS share link standard (keys lower case).
#[derive(Default, Debug)]
pub struct LinkSpec {
    pub protocol: String,
    pub name: String,
    pub host: String,
    pub port: i64,
    pub user: String,
    pub pass: String,
    pub has_pass: bool,
    pub q: BTreeMap<String, String>,
}

impl LinkSpec {
    fn new(protocol: &str) -> LinkSpec {
        LinkSpec { protocol: protocol.into(), ..Default::default() }
    }
    /// First non empty value among the keys.
    pub fn q(&self, keys: &[&str]) -> String {
        for k in keys {
            if let Some(v) = self.q.get(&k.to_lowercase()) {
                if !v.is_empty() {
                    return v.clone();
                }
            }
        }
        String::new()
    }
    pub fn set(&mut self, k: &str, v: &str) {
        if !v.is_empty() {
            self.q.insert(k.to_lowercase(), v.to_string());
        }
    }
    fn insecure(&self) -> bool {
        let v = self.q(&["allowInsecure", "allow_insecure", "insecure", "skip-cert-verify"]).to_lowercase();
        v == "1" || v == "true" || v == "yes"
    }
}

/// Link level failure. `Unsupported` links still become (unusable) nodes.
#[derive(Debug)]
pub enum LinkErr {
    Unsupported(String),
    Invalid(String),
}

impl std::fmt::Display for LinkErr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LinkErr::Unsupported(m) => write!(f, "unsupported: {m}"),
            LinkErr::Invalid(m) => f.write_str(m),
        }
    }
}

fn invalid(m: &str) -> LinkErr {
    LinkErr::Invalid(m.into())
}
fn unsupported(m: String) -> LinkErr {
    LinkErr::Unsupported(m)
}

// ---------------------------------------------------------------------------
// Go string helpers
// ---------------------------------------------------------------------------

/// Bytes to string with one U+FFFD per invalid byte, like Go's JSON encoder.
pub fn lossy(mut b: &[u8]) -> String {
    let mut s = String::new();
    loop {
        match std::str::from_utf8(b) {
            Ok(v) => {
                s.push_str(v);
                return s;
            }
            Err(e) => {
                let n = e.valid_up_to();
                s.push_str(std::str::from_utf8(&b[..n]).unwrap_or_default());
                s.push('\u{FFFD}');
                b = &b[n + 1..];
            }
        }
    }
}

/// `strconv.Quote` (printable runes are kept as they are).
pub fn go_quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{7}' => out.push_str("\\a"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{b}' => out.push_str("\\v"),
            c if (c as u32) < 0x20 || c as u32 == 0x7f => out.push_str(&format!("\\x{:02x}", c as u32)),
            c if c.is_control() => {
                if (c as u32) < 0x10000 {
                    out.push_str(&format!("\\u{:04x}", c as u32))
                } else {
                    out.push_str(&format!("\\U{:08x}", c as u32))
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub fn truncate(s: &str, n: usize) -> String {
    if s.len() > n {
        format!("{}…", lossy(&s.as_bytes()[..n]))
    } else {
        s.to_string()
    }
}

fn unescape(s: &str, plus: bool) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' => {
                let hex = |c: u8| (c as char).to_digit(16);
                if i + 2 >= b.len() {
                    return None;
                }
                let (h, l) = (hex(b[i + 1])?, hex(b[i + 2])?);
                out.push((h * 16 + l) as u8);
                i += 3;
            }
            b'+' if plus => {
                out.push(b' ');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    Some(lossy(&out))
}

/// `url.PathUnescape`, with Go's habit of returning "" for the error case
/// already applied by callers.
pub fn path_unescape(s: &str) -> Option<String> {
    unescape(s, false)
}

/// `url.ParseQuery`: pairs that fail to decode are skipped.
pub fn parse_query(raw: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for part in raw.split('&') {
        if part.contains(';') || part.is_empty() {
            continue;
        }
        let (k, v) = part.split_once('=').unwrap_or((part, ""));
        if let (Some(k), Some(v)) = (unescape(k, true), unescape(v, true)) {
            out.push((k, v));
        }
    }
    out
}

fn query_get<'a>(q: &'a [(String, String)], key: &str) -> &'a str {
    q.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str()).unwrap_or("")
}

const RAW_CFG: GeneralPurposeConfig = GeneralPurposeConfig::new().with_encode_padding(false).with_decode_padding_mode(DecodePaddingMode::RequireNone).with_decode_allow_trailing_bits(true);
const RAW_STD: GeneralPurpose = GeneralPurpose::new(&alphabet::STANDARD, RAW_CFG);
const RAW_URL: GeneralPurpose = GeneralPurpose::new(&alphabet::URL_SAFE, RAW_CFG);

/// Standard or URL alphabet base64, with or without padding and line breaks.
pub fn b64decode(s: &str) -> Result<Vec<u8>, String> {
    let cleaned: String = s.trim().chars().filter(|c| !matches!(c, '\n' | '\r' | ' ')).collect();
    let cleaned = cleaned.trim_end_matches('=');
    for enc in [RAW_STD, RAW_URL] {
        if let Ok(b) = enc.decode(cleaned) {
            return Ok(b);
        }
    }
    Err("invalid base64".into())
}

pub fn split_list(s: &str) -> Vec<String> {
    s.split(',').map(str::trim).filter(|p| !p.is_empty()).map(String::from).collect()
}

fn or_default(v: &str, d: &str) -> String {
    if v.is_empty() {
        d.into()
    } else {
        v.into()
    }
}

fn first_non_empty(a: &str, b: &str) -> String {
    if a.is_empty() {
        b.into()
    } else {
        a.into()
    }
}

/// Lower case hex of a SHA-256 pin from hex (optionally with colons) or base64.
fn normalize_pin(v: &str) -> String {
    let v = v.trim();
    let plain = v.replace(':', "").to_lowercase();
    if plain.len() == 64 && plain.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)) {
        return plain;
    }
    if let Ok(b) = b64decode(v) {
        if b.len() == 32 {
            return hex_lower(&b);
        }
    }
    String::new()
}

pub fn hex_lower(data: &[u8]) -> String {
    data.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn v2raya_id(raw: &str) -> String {
    let d = ring::digest::digest(&ring::digest::SHA256, raw.as_bytes());
    hex_lower(&d.as_ref()[..6])
}

// ---------------------------------------------------------------------------
// Authority parsing
// ---------------------------------------------------------------------------

pub struct Authority {
    pub user: String,
    pub pass: String,
    pub has_pass: bool,
    pub host: String,
    pub port: i64,
    pub query: Vec<(String, String)>,
    pub frag: String,
}

/// `scheme://[userinfo@]host[:port][/path][?query][#fragment]` without the
/// strictness of a URL parser (base64 userinfo, port lists, bare IPv6).
pub fn parse_authority(raw: &str) -> Result<Authority, String> {
    let i = raw.find("://").ok_or("missing scheme")?;
    let mut rest = &raw[i + 3..];
    let mut frag = String::new();
    if let Some(j) = rest.find('#') {
        frag = path_unescape(&rest[j + 1..]).unwrap_or_default();
        rest = &rest[..j];
    }
    let mut query = Vec::new();
    if let Some(j) = rest.find('?') {
        query = parse_query(&rest[j + 1..]);
        rest = &rest[..j];
    }
    if let Some(j) = rest.find('/') {
        rest = &rest[..j];
    }
    let (mut user, mut pass, mut has_pass) = (String::new(), String::new(), false);
    if let Some(j) = rest.rfind('@') {
        let info = &rest[..j];
        rest = &rest[j + 1..];
        if let Some(k) = info.find(':') {
            user = path_unescape(&info[..k]).unwrap_or_default();
            pass = path_unescape(&info[k + 1..]).unwrap_or_default();
            has_pass = true;
        } else {
            user = path_unescape(info).unwrap_or_default();
        }
    }
    let (host_part, port_part): (&str, &str);
    if rest.starts_with('[') {
        let end = rest.find(']').ok_or("bad IPv6 address")?;
        host_part = &rest[1..end];
        let tail = &rest[end + 1..];
        port_part = tail.strip_prefix(':').unwrap_or(tail);
    } else if let Some(j) = rest.rfind(':') {
        host_part = &rest[..j];
        port_part = &rest[j + 1..];
    } else {
        host_part = rest;
        port_part = "";
    }
    let host = host_part.to_string();
    let mut port = 0;
    let mut bad = false;
    if !port_part.is_empty() {
        if let Some(first) = port_part.split([',', '-']).find(|f| !f.is_empty()) {
            match first.parse::<i64>() {
                Ok(p) => port = p,
                Err(_) => bad = true,
            }
        }
    }
    if bad || host.is_empty() || !(1..=65535).contains(&port) {
        return Err("invalid host or port".into());
    }
    Ok(Authority { user, pass, has_pass, host, port, query, frag })
}

fn spec_from_url(raw: &str, protocol: &str) -> Result<LinkSpec, LinkErr> {
    let a = parse_authority(raw).map_err(LinkErr::Invalid)?;
    let mut s = LinkSpec::new(protocol);
    s.user = a.user;
    s.pass = a.pass;
    s.has_pass = a.has_pass;
    s.host = a.host;
    s.port = a.port;
    s.name = a.frag;
    for (k, _) in &a.query {
        s.q.insert(k.to_lowercase(), query_get(&a.query, k).to_string());
    }
    Ok(s)
}

// ---------------------------------------------------------------------------
// Links
// ---------------------------------------------------------------------------

/// Parses one share link. Links the core cannot run come back as nodes with
/// `unsupported` set so the user sees why instead of losing them.
pub fn parse_proxy_link(link: &str) -> Result<Node, String> {
    let link = link.trim();
    let i = link.find("://").ok_or("not a share link")?;
    let scheme = link[..i].to_lowercase();
    let result: Result<LinkSpec, LinkErr> = match scheme.as_str() {
        "vmess" => parse_vmess(link),
        "vless" => spec_from_url(link, "vless"),
        "trojan" => spec_from_url(link, "trojan"),
        "trojan-go" => spec_from_url(link, "trojan").and_then(|s| {
            let enc = s.q(&["encryption"]);
            if !enc.is_empty() && !enc.eq_ignore_ascii_case("none") {
                let name = enc.split(';').next().unwrap_or("").to_string();
                return Err(unsupported(format!("trojan-go encryption layer ({name})")));
            }
            Ok(s)
        }),
        "ss" => parse_shadowsocks(link),
        "socks5" | "socks" | "socks4" | "socks4a" | "socks5h" => parse_socks(link),
        "http" | "https" => spec_from_url(link, "http").map(|mut s| {
            if scheme == "https" {
                s.set("security", "tls");
            }
            s
        }),
        "hysteria2" | "hy2" => spec_from_url(link, "hysteria2").map(|mut s| {
            s.pass = if s.has_pass { format!("{}:{}", s.user, s.pass) } else { s.user.clone() };
            s
        }),
        "hysteria" | "hy" => Err(unsupported("Hysteria 1 is not supported by the core, use Hysteria 2".into())),
        "tuic" | "juicity" => spec_from_url(link, &scheme),
        "anytls" => spec_from_url(link, "anytls").map(|mut s| {
            if !s.has_pass {
                s.pass = s.user.clone();
            }
            s
        }),
        "wireguard" | "wg" => spec_from_url(link, "wireguard"),
        "ssr" | "snell" | "naive+https" | "naive" | "mieru" => Err(unsupported(format!("{scheme} is not supported by v2raya_core"))),
        _ => return Err(format!("unknown scheme {}", go_quote(&scheme))),
    };
    match result {
        Ok(spec) => Ok(build_node(&spec, link)),
        Err(LinkErr::Unsupported(reason)) => Ok(Node { id: v2raya_id(link), name: truncate(link, 60), protocol: link[..i].to_string(), unsupported: reason, ..Default::default() }),
        Err(LinkErr::Invalid(m)) => Err(m),
    }
}

fn json_str(j: &Map<String, Value>, k: &str) -> String {
    match j.get(k) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => format!("{}", n.as_f64().unwrap_or(0.0)),
        Some(Value::Bool(true)) => "true".into(),
        _ => String::new(),
    }
}

fn parse_vmess(link: &str) -> Result<LinkSpec, LinkErr> {
    let rest = &link["vmess://".len()..];
    let mut frag = String::new();
    let mut payload = rest;
    if let Some(j) = rest.find('#') {
        frag = path_unescape(&rest[j + 1..]).unwrap_or_default();
        payload = &rest[..j];
    }
    // v2rayN form: base64 of a JSON object.
    if let Ok(b) = b64decode(payload) {
        if String::from_utf8_lossy(&b).trim().starts_with('{') {
            let j: Map<String, Value> = serde_json::from_slice(&b).map_err(|_| invalid("invalid vmess JSON"))?;
            let str = |k: &str| json_str(&j, k);
            let port: i64 = str("port").parse().unwrap_or(0);
            let mut s = LinkSpec::new("vmess");
            s.name = str("ps");
            s.host = str("add");
            s.port = port;
            s.user = str("id");
            if s.name.is_empty() {
                s.name = frag;
            }
            if s.host.is_empty() || port < 1 || s.user.is_empty() {
                return Err(invalid("vmess link is missing address, port or id"));
            }
            s.set("scy", &str("scy"));
            s.set("aid", &str("aid"));
            let net = str("net").to_lowercase();
            s.set("type", &net);
            s.set("host", &str("host"));
            let htype = str("type");
            match net.as_str() {
                "grpc" => {
                    s.set("mode", &htype);
                    s.set("serviceName", &str("path"));
                }
                "kcp" | "mkcp" => {
                    s.set("headerType", &htype);
                    s.set("seed", &str("path"));
                }
                "quic" => s.set("headerType", &htype),
                _ => {
                    s.set("headerType", &htype);
                    s.set("path", &str("path"));
                }
            }
            let t = str("tls").to_lowercase();
            if t == "tls" || t == "true" {
                s.set("security", "tls");
            }
            s.set("sni", &str("sni"));
            s.set("alpn", &str("alpn"));
            s.set("fp", &str("fp"));
            s.set("allowInsecure", &str("allowInsecure"));
            s.set("insecure", &str("insecure"));
            return Ok(s);
        }
    }
    // AEAD URI form: vmess://[scy:]uuid@host:port?type=...
    let mut s = spec_from_url(link, "vmess")?;
    if s.has_pass {
        let user = s.user.clone();
        s.set("scy", &user);
        s.user = std::mem::take(&mut s.pass);
        s.has_pass = false;
    }
    let enc = s.q(&["encryption"]);
    s.set("scy", &enc);
    Ok(s)
}

const SS_STREAM: &[&str] = &[
    "rc4-md5", "aes-128-cfb", "aes-192-cfb", "aes-256-cfb", "aes-128-ctr", "aes-192-ctr", "aes-256-ctr", "chacha20", "chacha20-ietf", "salsa20", "bf-cfb", "camellia-128-cfb", "camellia-192-cfb", "camellia-256-cfb", "xchacha20",
];

fn parse_shadowsocks(link: &str) -> Result<LinkSpec, LinkErr> {
    let mut body = &link["ss://".len()..];
    let mut frag = String::new();
    if let Some(j) = body.find('#') {
        frag = path_unescape(&body[j + 1..]).unwrap_or_default();
        body = &body[..j];
    }
    let mut query = "";
    if let Some(j) = body.find('?') {
        query = &body[j + 1..];
        body = &body[..j];
    }
    body = body.strip_suffix('/').unwrap_or(body);
    let (method, password, hostport): (String, String, String);
    if let Some(at) = body.rfind('@') {
        let mut info = path_unescape(&body[..at]).ok_or_else(|| invalid("invalid shadowsocks userinfo"))?;
        hostport = body[at + 1..].to_string();
        if let Ok(b) = b64decode(&info) {
            let decoded = lossy(&b);
            if decoded.contains(':') && !info.contains(':') {
                info = decoded;
            }
        }
        let k = info.find(':').ok_or_else(|| invalid("invalid shadowsocks userinfo"))?;
        method = info[..k].to_string();
        password = info[k + 1..].to_string();
    } else {
        let b = b64decode(body).map_err(|_| invalid("invalid shadowsocks link"))?;
        let d = lossy(&b);
        let (at, k) = (d.rfind('@'), d.find(':'));
        match (at, k) {
            (Some(at), Some(k)) if k <= at => {
                method = d[..k].to_string();
                password = d[k + 1..at].to_string();
                hostport = d[at + 1..].to_string();
            }
            _ => return Err(invalid("invalid shadowsocks link")),
        }
    }
    let auth = parse_authority(&format!("ss://{hostport}")).map_err(LinkErr::Invalid)?;
    let mut method = method.to_lowercase();
    if SS_STREAM.contains(&method.as_str()) {
        return Err(unsupported(format!("stream cipher {method} is insecure and not supported")));
    }
    if method == "chacha20-poly1305" {
        method = "chacha20-ietf-poly1305".into();
    }
    match method.as_str() {
        "aes-128-gcm" | "aes-256-gcm" | "chacha20-ietf-poly1305" | "xchacha20-ietf-poly1305" | "2022-blake3-aes-128-gcm" | "2022-blake3-aes-256-gcm" | "2022-blake3-chacha20-poly1305" | "none" | "plain" => {}
        _ => return Err(unsupported(format!("cipher {method}"))),
    }
    let mut s = LinkSpec::new("ss");
    s.name = frag;
    s.host = auth.host;
    s.port = auth.port;
    s.user = method;
    s.pass = password;
    if !query.is_empty() {
        let values = parse_query(query);
        let plugin = query_get(&values, "plugin");
        if !plugin.is_empty() {
            let parts: Vec<&str> = plugin.split(';').collect();
            let name = parts[0];
            if name != "v2ray-plugin" && name != "xray-plugin" {
                return Err(unsupported(format!("shadowsocks plugin {name}")));
            }
            let mut opts: BTreeMap<&str, &str> = BTreeMap::new();
            for p in &parts[1..] {
                match p.split_once('=') {
                    Some((k, v)) => opts.insert(k, v),
                    None => opts.insert(p, "true"),
                };
            }
            let mode = opts.get("mode").copied().unwrap_or("");
            if !mode.is_empty() && mode != "websocket" {
                return Err(unsupported(format!("v2ray-plugin mode {mode}")));
            }
            s.set("type", "ws");
            s.set("host", opts.get("host").copied().unwrap_or(""));
            s.set("path", opts.get("path").copied().unwrap_or(""));
            if opts.contains_key("tls") {
                s.set("security", "tls");
            }
        }
    }
    Ok(s)
}

fn parse_socks(link: &str) -> Result<LinkSpec, LinkErr> {
    let mut s = spec_from_url(link, "socks")?;
    if !s.has_pass && !s.user.is_empty() {
        if let Ok(b) = b64decode(&s.user) {
            let d = lossy(&b);
            if let Some((u, p)) = d.split_once(':') {
                s.user = u.into();
                s.pass = p.into();
                s.has_pass = true;
            }
        }
    }
    Ok(s)
}

// ---------------------------------------------------------------------------
// Stream settings
// ---------------------------------------------------------------------------

struct StreamResult {
    settings: Map<String, Value>,
    transport: String,
    security: String,
    browser_fp: bool,
    unsupported: String,
}

fn tls_like(s: &LinkSpec) -> String {
    let mut sec = s.q(&["security"]).to_lowercase();
    if sec.is_empty() && s.q(&["tls"]) == "true" {
        sec = "tls".into();
    }
    sec
}

fn build_stream(s: &LinkSpec, default_security: &str) -> StreamResult {
    let mut r = StreamResult { settings: Map::new(), transport: String::new(), security: String::new(), browser_fp: false, unsupported: String::new() };
    let mut network = s.q(&["type", "net", "network"]).to_lowercase();
    let header = s.q(&["headerType"]).to_lowercase();
    match network.as_str() {
        "" | "tcp" | "raw" => network = "tcp".into(),
        "kcp" | "mkcp" => network = "kcp".into(),
        "splithttp" | "xhttp" => network = "xhttp".into(),
        "h2" | "http" => r.unsupported = "HTTP/2 transport (h2) is not supported by v2raya_core (Xray 26 removed it, use grpc, ws or xhttp)".into(),
        "quic" => r.unsupported = "QUIC transport is not supported by v2raya_core (Xray 26 removed it)".into(),
        "ws" | "grpc" | "httpupgrade" => {}
        other => r.unsupported = format!("unknown transport {other}"),
    }
    r.transport = network.clone();
    let host = s.q(&["host"]);
    let path = s.q(&["path"]);
    match network.as_str() {
        "tcp" => {
            if header == "http" {
                let mut req = Map::new();
                req.insert("path".into(), json!(split_list(&or_default(&path, "/"))));
                if !host.is_empty() {
                    req.insert("headers".into(), json!({"Host": split_list(&host)}));
                }
                r.settings.insert("tcpSettings".into(), json!({"header": {"type": "http", "request": req}}));
                r.transport = "tcp+http".into();
            }
        }
        "kcp" => {
            let mut k = Map::new();
            if !header.is_empty() && header != "none" {
                k.insert("header".into(), json!({"type": header}));
            }
            let seed = s.q(&["seed"]);
            if !seed.is_empty() {
                k.insert("seed".into(), json!(seed));
            } else if !path.is_empty() {
                k.insert("seed".into(), json!(path));
            }
            r.settings.insert("kcpSettings".into(), Value::Object(k));
        }
        "ws" => {
            let mut w = Map::new();
            w.insert("path".into(), json!(or_default(&path, "/")));
            if !host.is_empty() {
                w.insert("headers".into(), json!({"Host": host}));
            }
            r.settings.insert("wsSettings".into(), Value::Object(w));
        }
        "grpc" => {
            let mut g = Map::new();
            g.insert("serviceName".into(), json!(or_default(&s.q(&["serviceName"]), &path)));
            if s.q(&["mode"]).eq_ignore_ascii_case("multi") {
                g.insert("multiMode".into(), json!(true));
            }
            if !host.is_empty() {
                g.insert("authority".into(), json!(host));
            }
            r.settings.insert("grpcSettings".into(), Value::Object(g));
        }
        "httpupgrade" => {
            let mut h = Map::new();
            h.insert("path".into(), json!(or_default(&path, "/")));
            if !host.is_empty() {
                h.insert("host".into(), json!(host));
            }
            r.settings.insert("httpupgradeSettings".into(), Value::Object(h));
        }
        "xhttp" => {
            let mut x = Map::new();
            x.insert("path".into(), json!(or_default(&path, "/")));
            x.insert("mode".into(), json!(or_default(&s.q(&["mode"]), "auto")));
            if !host.is_empty() {
                x.insert("host".into(), json!(host));
            }
            let extra = s.q(&["extra"]);
            if !extra.is_empty() {
                if let Ok(v @ (Value::Object(_) | Value::Null)) = serde_json::from_str::<Value>(&extra) {
                    x.insert("extra".into(), v);
                }
            }
            r.settings.insert("xhttpSettings".into(), Value::Object(x));
        }
        _ => {}
    }
    r.settings.insert("network".into(), json!(network));
    let mut sec = tls_like(s);
    if sec.is_empty() {
        sec = default_security.into();
    }
    r.security = sec.clone();
    match sec.as_str() {
        "tls" => {
            let (tls, reason) = tls_for(s, false);
            if !reason.is_empty() {
                r.unsupported = first_non_empty(&r.unsupported, &reason);
            }
            r.browser_fp = tls.get("fingerprint").and_then(Value::as_str) != Some("unsafe");
            r.settings.insert("security".into(), json!("tls"));
            r.settings.insert("tlsSettings".into(), Value::Object(tls));
        }
        "reality" => {
            let fp = or_default(&s.q(&["fp"]), "chrome");
            let mut rs = Map::new();
            rs.insert("serverName".into(), json!(s.q(&["sni"])));
            rs.insert("fingerprint".into(), json!(fp));
            rs.insert("publicKey".into(), json!(s.q(&["pbk"])));
            rs.insert("shortId".into(), json!(s.q(&["sid"])));
            rs.insert("spiderX".into(), json!(s.q(&["spx"])));
            let pqv = s.q(&["pqv"]);
            if !pqv.is_empty() {
                rs.insert("mldsa65Verify".into(), json!(pqv));
            }
            if s.q(&["pbk"]).is_empty() {
                r.unsupported = first_non_empty(&r.unsupported, "REALITY link has no public key (pbk)");
            }
            r.settings.insert("security".into(), json!("reality"));
            r.settings.insert("realitySettings".into(), Value::Object(rs));
            r.browser_fp = true;
        }
        _ => {
            r.settings.insert("security".into(), json!("none"));
        }
    }
    r
}

/// Builds tlsSettings. `quic` selects the QUIC based protocols, where a uTLS
/// fingerprint does not apply.
fn tls_for(s: &LinkSpec, quic: bool) -> (Map<String, Value>, String) {
    let mut t = Map::new();
    let mut sni = s.q(&["sni", "peer", "servername", "serverName"]);
    if sni.is_empty() && !quic {
        sni = s.q(&["host"]);
    }
    if !sni.is_empty() {
        t.insert("serverName".into(), json!(sni));
    }
    let alpn = split_list(&s.q(&["alpn"]));
    if !alpn.is_empty() {
        t.insert("alpn".into(), json!(alpn));
    }
    let ech = s.q(&["ech"]);
    if !ech.is_empty() {
        t.insert("echConfigList".into(), json!(ech));
    }
    let mut reason = String::new();
    let pin = normalize_pin(&s.q(&["pin", "pinSHA256", "pcs", "pinnedPeerCertSha256", "pinned_certchain_sha256", "pinned_peer_certificate_chain_sha256"]));
    if !pin.is_empty() {
        t.insert("pinnedPeerCertSha256".into(), json!(pin));
    } else if s.insecure() {
        reason = "link asks to skip certificate verification, which Xray 26 no longer supports and the link has no certificate pin".into();
    }
    if !quic {
        let fp = s.q(&["fp", "client-fingerprint"]).to_lowercase();
        match fp.as_str() {
            "" | "golang" | "none" | "unsafe" => t.insert("fingerprint".into(), json!("unsafe")),
            _ => t.insert("fingerprint".into(), json!(fp)),
        };
    }
    (t, reason)
}

fn host_port(host: &str, port: i64) -> String {
    if host.contains(':') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    }
}

fn atoi(v: &str) -> Option<i64> {
    v.parse::<i64>().ok()
}

// ---------------------------------------------------------------------------
// Node assembly
// ---------------------------------------------------------------------------

pub fn build_node(s: &LinkSpec, raw: &str) -> Node {
    let mut n = Node { id: v2raya_id(raw), name: s.name.clone(), protocol: s.protocol.clone(), server: s.host.clone(), port: s.port, security: "none".into(), transport: "tcp".into(), ..Default::default() };
    if n.name.is_empty() {
        n.name = format!("{} {}:{}", s.protocol, s.host, s.port);
    }
    let mut ob = Map::new();
    ob.insert("protocol".into(), json!(s.protocol));
    let addr = s.host.clone();

    fn apply(n: &mut Node, ob: &mut Map<String, Value>, r: StreamResult) {
        n.transport = r.transport;
        n.security = r.security;
        n.browser_fp = r.browser_fp;
        if !r.unsupported.is_empty() {
            n.unsupported = r.unsupported;
        }
        if !r.settings.is_empty() {
            ob.insert("streamSettings".into(), Value::Object(r.settings));
        }
    }

    match s.protocol.as_str() {
        "vless" => {
            let mut user = Map::new();
            user.insert("id".into(), json!(s.user));
            user.insert("encryption".into(), json!(or_default(&s.q(&["encryption"]), "none")));
            let f = s.q(&["flow"]);
            if !f.is_empty() {
                user.insert("flow".into(), json!(f));
            }
            ob.insert("settings".into(), json!({"vnext": [{"address": addr, "port": s.port, "users": [user]}]}));
            apply(&mut n, &mut ob, build_stream(s, "none"));
        }
        "vmess" => {
            let user = json!({"id": s.user, "security": or_default(&s.q(&["scy"]), "auto")});
            ob.insert("settings".into(), json!({"vnext": [{"address": addr, "port": s.port, "users": [user]}]}));
            apply(&mut n, &mut ob, build_stream(s, "none"));
        }
        "trojan" => {
            let pw = if s.has_pass { format!("{}:{}", s.user, s.pass) } else { s.user.clone() };
            ob.insert("settings".into(), json!({"servers": [{"address": addr, "port": s.port, "password": pw}]}));
            apply(&mut n, &mut ob, build_stream(s, "tls"));
        }
        "ss" => {
            ob.insert("protocol".into(), json!("shadowsocks"));
            let method = if s.user == "plain" { "none".to_string() } else { s.user.clone() };
            ob.insert("settings".into(), json!({"servers": [{"address": addr, "port": s.port, "method": method, "password": s.pass}]}));
            if !s.q(&["type"]).is_empty() {
                apply(&mut n, &mut ob, build_stream(s, "none"));
            }
        }
        "socks" | "http" => {
            let mut server = Map::new();
            server.insert("address".into(), json!(addr));
            server.insert("port".into(), json!(s.port));
            if !s.user.is_empty() {
                server.insert("users".into(), json!([{"user": s.user, "pass": s.pass}]));
            }
            ob.insert("settings".into(), json!({"servers": [server]}));
            if tls_like(s) == "tls" {
                let (tls, reason) = tls_for(s, false);
                n.browser_fp = tls.get("fingerprint").and_then(Value::as_str) != Some("unsafe");
                ob.insert("streamSettings".into(), json!({"network": "tcp", "security": "tls", "tlsSettings": tls}));
                n.security = "tls".into();
                n.unsupported = reason;
            }
        }
        "hysteria2" => {
            let (mut tls, mut reason) = tls_for(s, true);
            if !tls.contains_key("alpn") {
                tls.insert("alpn".into(), json!(["h3"]));
            }
            ob.insert("protocol".into(), json!("hysteria"));
            ob.insert("settings".into(), json!({"version": 2, "address": addr, "port": s.port}));
            let mut stream = Map::new();
            stream.insert("network".into(), json!("hysteria"));
            stream.insert("hysteriaSettings".into(), json!({"version": 2, "auth": s.pass}));
            stream.insert("security".into(), json!("tls"));
            stream.insert("tlsSettings".into(), Value::Object(tls));
            let obfs = s.q(&["obfs"]).to_lowercase();
            if !obfs.is_empty() && obfs != "none" {
                if obfs != "salamander" {
                    reason = first_non_empty(&reason, &format!("unknown Hysteria2 obfuscation {obfs}"));
                } else {
                    stream.insert("finalmask".into(), json!({"udp": [{"type": "salamander", "settings": {"password": s.q(&["obfs-password", "obfs_password"])}}]}));
                }
            }
            ob.insert("streamSettings".into(), Value::Object(stream));
            n.transport = "hysteria2".into();
            n.security = "tls".into();
            n.unsupported = reason;
        }
        "tuic" => {
            let (tls, reason) = tls_for(s, true);
            let mut settings = Map::new();
            settings.insert("address".into(), json!(host_port(&addr, s.port)));
            settings.insert("uuid".into(), json!(s.user));
            settings.insert("password".into(), json!(s.pass));
            settings.insert("congestion_control".into(), json!(or_default(&s.q(&["congestion_control", "congestion-controller"]), "bbr")));
            settings.insert("udp_relay_mode".into(), json!(or_default(&s.q(&["udp_relay_mode", "udp-relay-mode"]), "native")));
            if let Some(v) = tls.get("serverName") {
                settings.insert("sni".into(), v.clone());
            }
            if let Some(v) = tls.get("alpn") {
                settings.insert("alpn".into(), v.clone());
            }
            if let Some(v) = tls.get("pinnedPeerCertSha256") {
                settings.insert("pinned_peer_certificate_chain_sha256".into(), v.clone());
            }
            let v = s.q(&["disable_sni"]);
            if v == "1" || v == "true" {
                settings.insert("disable_sni".into(), json!(true));
            }
            ob.insert("settings".into(), Value::Object(settings));
            n.transport = "tuic".into();
            n.security = "tls".into();
            n.unsupported = reason;
        }
        "juicity" => {
            let (tls, mut reason) = tls_for(s, true);
            let mut settings = Map::new();
            settings.insert("address".into(), json!(host_port(&addr, s.port)));
            settings.insert("uuid".into(), json!(s.user));
            settings.insert("password".into(), json!(s.pass));
            settings.insert("congestion_control".into(), json!(or_default(&s.q(&["congestion_control"]), "bbr")));
            if let Some(v) = tls.get("serverName") {
                settings.insert("sni".into(), v.clone());
            }
            let pin = s.q(&["pinned_certchain_sha256"]);
            if !pin.is_empty() {
                settings.insert("pinned_certchain_sha256".into(), json!(pin));
                reason.clear();
            }
            ob.insert("settings".into(), Value::Object(settings));
            n.transport = "juicity".into();
            n.security = "tls".into();
            n.unsupported = reason;
        }
        "anytls" => {
            let (tls, reason) = tls_for(s, true);
            let mut settings = Map::new();
            settings.insert("address".into(), json!(addr));
            settings.insert("port".into(), json!(s.port));
            settings.insert("password".into(), json!(s.pass));
            if let Some(v) = tls.get("serverName") {
                settings.insert("sni".into(), v.clone());
            }
            if let Some(v) = tls.get("pinnedPeerCertSha256") {
                settings.insert("pinned_peer_certificate_chain_sha256".into(), v.clone());
            }
            let v = s.q(&["idle_session_check_interval", "min_idle_sessions"]);
            if !v.is_empty() {
                if let Some(i) = atoi(&v) {
                    settings.insert("min_idle_sessions".into(), json!(i));
                }
            }
            ob.insert("settings".into(), Value::Object(settings));
            n.transport = "anytls".into();
            n.security = "tls".into();
            n.unsupported = reason;
        }
        "wireguard" => {
            let public = s.q(&["publickey", "public-key", "peer"]);
            let mut peer = Map::new();
            peer.insert("publicKey".into(), json!(public));
            peer.insert("endpoint".into(), json!(host_port(&addr, s.port)));
            peer.insert("allowedIPs".into(), json!(["0.0.0.0/0", "::/0"]));
            let psk = s.q(&["presharedkey", "psk", "pre-shared-key"]);
            if !psk.is_empty() {
                peer.insert("preSharedKey".into(), json!(psk));
            }
            let mut settings = Map::new();
            settings.insert("secretKey".into(), json!(s.user));
            settings.insert("address".into(), json!(split_list(&or_default(&s.q(&["address", "ip"]), "10.0.0.2/32"))));
            settings.insert("peers".into(), json!([peer]));
            settings.insert("mtu".into(), json!(1280));
            if let Some(mtu) = atoi(&s.q(&["mtu"])) {
                if mtu > 0 {
                    settings.insert("mtu".into(), json!(mtu));
                }
            }
            let res = split_list(&s.q(&["reserved"]));
            if res.len() == 3 {
                let r: Vec<i64> = res.iter().map(|v| atoi(v).unwrap_or(0)).collect();
                settings.insert("reserved".into(), json!(r));
            }
            if public.is_empty() || s.user.is_empty() {
                n.unsupported = "WireGuard link is missing the private or public key".into();
            }
            ob.insert("settings".into(), Value::Object(settings));
            n.transport = "udp".into();
            n.security = "wireguard".into();
        }
        _ => {}
    }
    // Flow is only valid on a direct TCP stream with TLS or REALITY.
    let flow = s.q(&["flow"]);
    if s.protocol == "vless" && !flow.is_empty() && (n.security == "none" || n.transport != "tcp") && n.unsupported.is_empty() {
        n.unsupported = format!("flow {flow} needs the tcp transport with TLS or REALITY");
    }
    n.outbound = Some(ob);
    n
}

// ---------------------------------------------------------------------------
// Subscriptions
// ---------------------------------------------------------------------------

/// Parses a block of text with one share link per line. Returns the nodes and
/// one message per rejected line.
pub fn parse_link_list(text: &str) -> (Vec<Node>, Vec<String>) {
    let mut nodes = Vec::new();
    let mut problems = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for line in text.split(['\n', '\r']) {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            continue;
        }
        match parse_proxy_link(line) {
            Err(e) => problems.push(format!("{}: {}", truncate(line, 48), e)),
            Ok(n) => {
                if seen.insert(n.id.clone()) {
                    nodes.push(n);
                }
            }
        }
    }
    (nodes, problems)
}

pub type Parsed = (Vec<Node>, Vec<String>);

/// Understands a Clash YAML document, a base64 encoded list and a plain list
/// of share links.
pub fn parse_subscription(body: &[u8]) -> Result<Parsed, (Vec<String>, String)> {
    let full = String::from_utf8_lossy(body);
    let text = full.trim();
    let mut text = text.strip_prefix('\u{feff}').unwrap_or(text).to_string();
    if text.is_empty() {
        return Err((vec![], "the subscription is empty".into()));
    }
    if (text.contains("proxies:") && !text.contains("://")) || text.starts_with("proxies:") || text.contains("\nproxies:") {
        return parse_clash(&text);
    }
    if !text.contains("://") {
        if let Ok(b) = b64decode(&text) {
            text = lossy(&b);
            if text.contains("proxies:") {
                return parse_clash(&text);
            }
        }
    }
    let (nodes, problems) = parse_link_list(&text);
    if nodes.is_empty() {
        return Err((problems, "no usable share links were found in the subscription".into()));
    }
    Ok((nodes, problems))
}

fn parse_clash(text: &str) -> Result<Parsed, (Vec<String>, String)> {
    let mut doc: serde_yaml::Value = serde_yaml::from_str(text).map_err(|e| (vec![], format!("invalid Clash YAML: {}", go_yaml_error(&e))))?;
    let _ = doc.apply_merge();
    let json: Value = serde_yaml::from_value(doc).map_err(|e| (vec![], format!("invalid Clash YAML: {e}")))?;
    let proxies: Vec<Value> = match json {
        Value::Null => vec![],
        Value::Object(mut m) => match m.remove("proxies") {
            None | Some(Value::Null) => vec![],
            Some(Value::Array(a)) => a,
            Some(_) => return Err((vec![], "invalid Clash YAML: yaml: unmarshal errors: cannot unmarshal into []map[string]interface {}".into())),
        },
        _ => return Err((vec![], "invalid Clash YAML: yaml: unmarshal errors: cannot unmarshal into struct".into())),
    };
    let mut nodes = Vec::new();
    let mut problems = Vec::new();
    for p in proxies {
        let m = match p {
            Value::Object(m) => m,
            Value::Null => Map::new(),
            _ => return Err((vec![], "invalid Clash YAML: yaml: unmarshal errors: cannot unmarshal into map[string]interface {}".into())),
        };
        match clash_node(&m) {
            Ok(n) => nodes.push(n),
            Err(e) => problems.push(format!("{}: {}", sprint(m.get("name")), e)),
        }
    }
    if nodes.is_empty() {
        return Err((problems, "no usable proxies were found in the Clash file".into()));
    }
    Ok((nodes, problems))
}

/// Rewrites a libyaml syntax error the way yaml.v3 reports it:
/// `yaml: line N: problem`, where N prefers the context mark of the error.
fn go_yaml_error(e: &serde_yaml::Error) -> String {
    let text = e.to_string();
    let mark = |s: &str| -> Option<i64> { s.split(" at line ").nth(1)?.split_whitespace().next()?.parse().ok() };
    let (problem_part, context_part) = match text.split_once(", while ") {
        Some((p, c)) => (p, Some(c)),
        None => (text.as_str(), None),
    };
    let problem = problem_part.split(" at line ").next().unwrap_or(problem_part);
    let scanner = context_part.is_some_and(|c| c.starts_with("scanning"));
    let mut line = 0;
    if let Some(l) = context_part.and_then(mark).map(|l| l - 1).filter(|l| *l != 0) {
        line = l + i64::from(scanner);
    } else if let Some(l) = mark(problem_part).map(|l| l - 1).filter(|l| *l != 0) {
        line = l + i64::from(scanner);
    }
    if line != 0 {
        format!("yaml: line {line}: {problem}")
    } else {
        format!("yaml: {problem}")
    }
}

/// `fmt.Sprint` of a decoded YAML value.
fn sprint(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => "<nil>".into(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Number(n)) => number_text(n),
        Some(other) => other.to_string(),
    }
}

fn number_text(n: &serde_json::Number) -> String {
    if let Some(i) = n.as_i64() {
        i.to_string()
    } else if let Some(u) = n.as_u64() {
        u.to_string()
    } else {
        format!("{}", n.as_f64().unwrap_or(0.0))
    }
}

fn cstr(m: Option<&Map<String, Value>>, keys: &[&str]) -> String {
    let Some(m) = m else { return String::new() };
    for k in keys {
        match m.get(*k) {
            Some(Value::String(v)) if !v.is_empty() => return v.clone(),
            Some(Value::Number(n)) => return number_text(n),
            Some(Value::Bool(b)) => return b.to_string(),
            _ => {}
        }
    }
    String::new()
}

fn cmap<'a>(m: Option<&'a Map<String, Value>>, k: &str) -> Option<&'a Map<String, Value>> {
    m?.get(k)?.as_object()
}

fn first_of(v: Option<&Value>) -> Option<String> {
    match v {
        Some(Value::Array(a)) if !a.is_empty() => Some(sprint(a.first())),
        _ => None,
    }
}

fn clash_node(p: &Map<String, Value>) -> Result<Node, LinkErr> {
    let pm = Some(p);
    let typ = cstr(pm, &["type"]).to_lowercase();
    let port: i64 = cstr(pm, &["port"]).parse().unwrap_or(0);
    if cstr(pm, &["server"]).is_empty() || port < 1 {
        return Err(invalid("missing server or port"));
    }
    let raw = super::go_compact(&Value::Object(p.clone()));
    let mut s = LinkSpec::new("");
    s.name = cstr(pm, &["name"]);
    s.host = cstr(pm, &["server"]);
    s.port = port;
    if cstr(pm, &["tls"]) == "true" {
        s.set("security", "tls");
    }
    s.set("sni", &cstr(pm, &["servername", "sni"]));
    if cstr(pm, &["skip-cert-verify"]) == "true" {
        s.set("allowInsecure", "1");
    }
    s.set("fp", &cstr(pm, &["client-fingerprint"]));
    if let Some(Value::Array(alpn)) = p.get("alpn") {
        let parts: Vec<String> = alpn.iter().map(|a| sprint(Some(a))).collect();
        s.set("alpn", &parts.join(","));
    }
    let network = cstr(pm, &["network"]).to_lowercase();
    if !network.is_empty() {
        s.set("type", &network);
    }
    if let Some(ws) = cmap(pm, "ws-opts") {
        s.set("path", &cstr(Some(ws), &["path"]));
        if let Some(h) = cmap(Some(ws), "headers") {
            s.set("host", &cstr(Some(h), &["Host", "host"]));
        }
    }
    if let Some(g) = cmap(pm, "grpc-opts") {
        s.set("serviceName", &cstr(Some(g), &["grpc-service-name"]));
    }
    if let Some(h) = cmap(pm, "http-opts") {
        if network == "http" {
            s.set("headerType", "http");
            s.set("type", "tcp");
            if let Some(path) = first_of(h.get("path")) {
                s.set("path", &path);
            }
            if let Some(hd) = cmap(Some(h), "headers") {
                if let Some(host) = first_of(hd.get("Host")) {
                    s.set("host", &host);
                }
            }
        }
    }
    if network == "h2" {
        s.set("type", "h2");
    }
    if let Some(r) = cmap(pm, "reality-opts") {
        s.set("security", "reality");
        s.set("pbk", &cstr(Some(r), &["public-key"]));
        s.set("sid", &cstr(Some(r), &["short-id"]));
    }
    match typ.as_str() {
        "vless" => {
            s.protocol = "vless".into();
            s.user = cstr(pm, &["uuid"]);
            s.set("flow", &cstr(pm, &["flow"]));
            s.set("encryption", &cstr(pm, &["encryption"]));
        }
        "vmess" => {
            s.protocol = "vmess".into();
            s.user = cstr(pm, &["uuid"]);
            s.set("scy", &cstr(pm, &["cipher"]));
        }
        "trojan" => {
            s.protocol = "trojan".into();
            s.user = cstr(pm, &["password"]);
            if cstr(pm, &["tls"]).is_empty() {
                s.set("security", "tls");
            }
        }
        "ss" => {
            s.protocol = "ss".into();
            s.user = cstr(pm, &["cipher"]).to_lowercase();
            s.pass = cstr(pm, &["password"]);
            if SS_STREAM.contains(&s.user.as_str()) {
                return Err(unsupported(format!("stream cipher {}", s.user)));
            }
            let plugin = cstr(pm, &["plugin"]);
            if !plugin.is_empty() {
                if plugin != "v2ray-plugin" {
                    return Err(unsupported(format!("shadowsocks plugin {plugin}")));
                }
                let opts = cmap(pm, "plugin-opts");
                s.set("type", "ws");
                s.set("path", &cstr(opts, &["path"]));
                s.set("host", &cstr(opts, &["host"]));
                if cstr(opts, &["tls"]) == "true" {
                    s.set("security", "tls");
                }
            }
            if s.user == "chacha20-poly1305" {
                s.user = "chacha20-ietf-poly1305".into();
            }
        }
        "socks5" | "socks" => {
            s.protocol = "socks".into();
            s.user = cstr(pm, &["username"]);
            s.pass = cstr(pm, &["password"]);
        }
        "http" => {
            s.protocol = "http".into();
            s.user = cstr(pm, &["username"]);
            s.pass = cstr(pm, &["password"]);
        }
        "hysteria2" | "hy2" => {
            s.protocol = "hysteria2".into();
            s.pass = cstr(pm, &["password"]);
            s.set("obfs", &cstr(pm, &["obfs"]));
            s.set("obfs-password", &cstr(pm, &["obfs-password"]));
            s.set("pinSHA256", &cstr(pm, &["fingerprint"]));
        }
        "tuic" => {
            s.protocol = "tuic".into();
            s.user = cstr(pm, &["uuid"]);
            s.pass = cstr(pm, &["password"]);
            s.set("congestion_control", &cstr(pm, &["congestion-controller"]));
            s.set("udp_relay_mode", &cstr(pm, &["udp-relay-mode"]));
        }
        "anytls" => {
            s.protocol = "anytls".into();
            s.pass = cstr(pm, &["password"]);
        }
        "juicity" => {
            s.protocol = "juicity".into();
            s.user = cstr(pm, &["uuid"]);
            s.pass = cstr(pm, &["password"]);
        }
        "wireguard" => {
            s.protocol = "wireguard".into();
            s.user = cstr(pm, &["private-key"]);
            s.set("publickey", &cstr(pm, &["public-key"]));
            s.set("presharedkey", &cstr(pm, &["pre-shared-key"]));
            s.set("address", &cstr(pm, &["ip"]));
            s.set("mtu", &cstr(pm, &["mtu"]));
            if let Some(Value::Array(r)) = p.get("reserved") {
                if r.len() == 3 {
                    s.set("reserved", &format!("{},{},{}", sprint(r.first()), sprint(r.get(1)), sprint(r.get(2))));
                }
            }
        }
        _ => return Err(unsupported(format!("Clash proxy type {}", go_quote(&typ)))),
    }
    Ok(build_node(&s, &format!("clash:{raw}")))
}
