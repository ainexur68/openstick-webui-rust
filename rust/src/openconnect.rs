//! OpenConnect client profiles (openconnect.go). The JSON profile under the
//! console state directory is the source of truth. Each save renders an
//! `openconnect --config` file, an environment file for the systemd unit and
//! 0600 secret files. Nothing runs in the background: the unit only exists while
//! the VPN is up (or when autostart is explicitly enabled), and status is
//! computed per request.

use crate::actions::{set_clock_steps, valid_interface, ActionRequest, Plan, ERR_UNKNOWN_ACTION};
use crate::app::App;
use crate::exec::{command, output, run, Cancel, Step};
use crate::http::{respond, Resp, Rq};
use crate::util::{atomic_write, choice, clean_lines, glob, number, path_err, read_text};
use base64::engine::{general_purpose::GeneralPurposeConfig, DecodePaddingMode, GeneralPurpose};
use base64::{alphabet, Engine};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

const UNIT_TEMPLATE: &str = include_str!("../../deploy/openstick-openconnect@.service");
const WRAPPER_SCRIPT: &str = include_str!("../../deploy/openstick-openconnect-wrapper.sh");

const TUNNEL: &str = "ocvpn0";
const BINARY: &str = "/usr/sbin/openconnect";
const VPNC: &str = "/usr/share/vpnc-scripts/vpnc-script";

const NAME_ERR: &str = "profile name must be 1–15 letters, digits, dots, underscores or hyphens";
const V2RAYA_ERR: &str = "v2rayA (openstick-v2raya.service) is running. Stop it first: OpenConnect and v2rayA cannot be used at the same time.";

// ---------------------------------------------------------------------------
// Paths (Go package variables overridden by tests)
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct Paths {
    config_dir: PathBuf,
    unit: PathBuf,
    wrapper: PathBuf,
    status: PathBuf,
    reload: bool,
}

impl Paths {
    fn system() -> Paths {
        Paths {
            config_dir: "/etc/openstick/openconnect".into(),
            unit: "/etc/systemd/system/openstick-openconnect@.service".into(),
            wrapper: "/usr/local/lib/openstick-openconnect/vpnc-wrapper".into(),
            status: "/run/openstick-openconnect/status".into(),
            reload: true,
        }
    }
    fn dir(&self, name: &str) -> PathBuf {
        self.config_dir.join(format!("{name}.d"))
    }
    fn file(&self, name: &str, ext: &str) -> PathBuf {
        self.config_dir.join(format!("{name}.{ext}"))
    }
}

/// Tests redirect the system paths per state directory, so parallel tests do not collide.
#[cfg(test)]
static TEST_PATHS: std::sync::Mutex<Vec<(PathBuf, Paths)>> = std::sync::Mutex::new(Vec::new());

fn paths(app: &App) -> Paths {
    #[cfg(test)]
    if let Some((_, p)) = TEST_PATHS.lock().unwrap().iter().find(|(state, _)| *state == app.state) {
        return p.clone();
    }
    let _ = app;
    Paths::system()
}

fn unit_name(name: &str) -> String {
    format!("openstick-openconnect@{name}.service")
}

fn profile_dir(app: &App) -> PathBuf {
    app.state.join("openconnect")
}

// ---------------------------------------------------------------------------
// Profile model
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(default)]
struct Profile {
    name: String,
    server: String,
    protocol: String,
    username: String,
    #[serde(rename = "authGroup")]
    auth_group: String,
    #[serde(rename = "userGroup")]
    user_group: String,
    sni: String,
    resolve: String,
    #[serde(rename = "serverCerts")]
    server_certs: String,
    #[serde(rename = "noSystemTrust")]
    no_system_trust: bool,
    #[serde(rename = "tokenMode")]
    token_mode: String,
    #[serde(rename = "userAgent")]
    user_agent: String,
    os: String,
    #[serde(rename = "versionString")]
    version_string: String,
    #[serde(rename = "localHostname")]
    local_hostname: String,
    #[serde(rename = "noDtls")]
    no_dtls: bool,
    #[serde(rename = "dtlsCiphers")]
    dtls_ciphers: String,
    #[serde(rename = "baseMtu")]
    base_mtu: i64,
    mtu: i64,
    #[serde(rename = "forceDpd")]
    force_dpd: i64,
    #[serde(rename = "forceTrojan")]
    force_trojan: i64,
    #[serde(rename = "reconnectTimeout")]
    reconnect_timeout: i64,
    #[serde(rename = "noHttpKeepalive")]
    no_http_keepalive: bool,
    #[serde(rename = "allowInsecureCrypto")]
    allow_insecure_crypto: bool,
    pfs: bool,
    #[serde(rename = "routeSelf")]
    route_self: bool,
    extra: String,
}

/// The profile plus the redacted secret state that the UI may see.
#[derive(Serialize)]
struct ProfileView {
    #[serde(flatten)]
    profile: Profile,
    #[serde(rename = "hasPassword")]
    has_password: bool,
    #[serde(rename = "hasTokenSecret")]
    has_token_secret: bool,
    #[serde(rename = "hasKeyPassword")]
    has_key_password: bool,
    #[serde(rename = "hasCert")]
    has_cert: bool,
    #[serde(rename = "hasKey")]
    has_key: bool,
    #[serde(rename = "hasCa")]
    has_ca: bool,
    enabled: bool,
}

const PROTOCOLS: &[&str] = &["anyconnect", "nc", "gp", "pulse", "f5", "fortinet", "array"];
const OS_NAMES: &[&str] = &["", "linux", "linux-64", "win", "mac-intel", "android", "apple-ios"];

// ---------------------------------------------------------------------------
// Hand written equivalents of the Go regular expressions
// ---------------------------------------------------------------------------

fn run_of(b: &[u8], class: impl Fn(u8) -> bool) -> usize {
    b.iter().take_while(|c| class(**c)).count()
}

/// `^(https?://)?[A-Za-z0-9._\-\[\]:]{1,253}(/[A-Za-z0-9._~/%\-]*)?$`
fn server_pattern(s: &str) -> bool {
    fn body(b: &[u8]) -> bool {
        let host = run_of(b, |c| c.is_ascii_alphanumeric() || b"._-[]:".contains(&c));
        if host == 0 || host > 253 {
            return false;
        }
        let rest = &b[host..];
        rest.is_empty() || (rest[0] == b'/' && rest.iter().all(|c| c.is_ascii_alphanumeric() || b"._~/%-".contains(c)))
    }
    let b = s.as_bytes();
    // The scheme is optional and backtracking is possible ("https:" is also a host run).
    ["https://", "http://"].iter().any(|p| s.starts_with(p) && body(&b[p.len()..])) || body(b)
}

/// `^[A-Za-z0-9]([A-Za-z0-9.\-]{0,251}[A-Za-z0-9])?$`
fn host_pattern(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b.len() <= 253
        && b[0].is_ascii_alphanumeric()
        && b[b.len() - 1].is_ascii_alphanumeric()
        && b.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'.' || *c == b'-')
}

/// `^[A-Za-z0-9.\-]{1,253}:[0-9a-fA-F.:]{2,45}$`
fn resolve_pattern(s: &str) -> bool {
    let Some((host, ip)) = s.split_once(':') else { return false };
    (1..=253).contains(&host.len())
        && host.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'.' || c == b'-')
        && (2..=45).contains(&ip.len())
        && ip.bytes().all(|c| c.is_ascii_hexdigit() || c == b'.' || c == b':')
}

/// `^(pin-sha256:[A-Za-z0-9+/=_\-]{20,64}|(sha1:|sha256:)?[0-9A-Fa-f:]{20,128})$`
fn fingerprint_pattern(s: &str) -> bool {
    if let Some(rest) = s.strip_prefix("pin-sha256:") {
        if (20..=64).contains(&rest.len()) && rest.bytes().all(|c| c.is_ascii_alphanumeric() || b"+/=_-".contains(&c)) {
            return true;
        }
    }
    let hex = s.strip_prefix("sha1:").or_else(|| s.strip_prefix("sha256:")).unwrap_or(s);
    (20..=128).contains(&hex.len()) && hex.bytes().all(|c| c.is_ascii_hexdigit() || c == b':')
}

/// `^[A-Za-z0-9:+!\-_@=.]{1,512}$`
fn cipher_pattern(s: &str) -> bool {
    (1..=512).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_alphanumeric() || b":+!-_@=.".contains(&c))
}

// ---------------------------------------------------------------------------
// Option allow and deny lists
// ---------------------------------------------------------------------------

/// Long options from `openconnect --help` (9.12). The value says whether the option takes an argument.
const KNOWN_OPTIONS: &[(&str, bool)] = &[
    ("config", true), ("version", false), ("help", false), ("protocol", true), ("user", true),
    ("no-passwd", false), ("non-inter", false), ("passwd-on-stdin", false), ("authgroup", true),
    ("form-entry", true), ("certificate", true), ("sslkey", true), ("cert-expire-warning", true),
    ("usergroup", true), ("key-password", true), ("external-browser", true),
    ("key-password-from-fsid", false), ("token-mode", true), ("token-secret", true),
    ("servercert", true), ("no-system-trust", false), ("cafile", true), ("server", true),
    ("proxy", true), ("proxy-auth", true), ("no-proxy", false), ("libproxy", false),
    ("reconnect-timeout", true), ("resolve", true), ("sni", true), ("passtos", false),
    ("dtls-local-port", true), ("cookie", true), ("cookie-on-stdin", false), ("authenticate", false),
    ("cookieonly", false), ("printcookie", false), ("background", false), ("pid-file", true),
    ("setuid", true), ("syslog", false), ("verbose", false), ("quiet", false),
    ("dump-http-traffic", false), ("timestamp", false), ("interface", true), ("script", true),
    ("script-tun", false), ("disable-ipv6", false), ("xmlconfig", true), ("mtu", true),
    ("base-mtu", true), ("deflate", false), ("no-deflate", false), ("force-dpd", true), ("pfs", false),
    ("no-dtls", false), ("dtls-ciphers", true), ("queue-len", true), ("useragent", true),
    ("local-hostname", true), ("os", true), ("version-string", true), ("csd-user", true),
    ("csd-wrapper", true), ("force-trojan", true), ("no-external-auth", false),
    ("no-http-keepalive", false), ("no-xmlpost", false), ("allow-insecure-crypto", false),
    ("mca-certificate", true), ("mca-key", true), ("mca-key-password", true),
];

/// Options the console sets itself through dedicated fields or the systemd unit.
const MANAGED_OPTIONS: &[&str] = &[
    "protocol", "user", "authgroup", "usergroup", "key-password", "token-mode", "token-secret",
    "servercert", "no-system-trust", "server", "reconnect-timeout", "resolve", "sni", "mtu",
    "base-mtu", "force-dpd", "pfs", "no-dtls", "dtls-ciphers", "useragent", "local-hostname", "os",
    "version-string", "force-trojan", "no-http-keepalive", "allow-insecure-crypto", "certificate",
    "sslkey", "cafile", "disable-ipv6", "non-inter", "passwd-on-stdin", "interface",
];

/// Options that read or write arbitrary paths, run programs, drop privileges,
/// expose credentials in logs or alter how the console drives the service.
const FORBIDDEN_OPTIONS: &[&str] = &[
    "config", "script", "script-tun", "setuid", "csd-user", "csd-wrapper", "external-browser",
    "pid-file", "background", "syslog", "xmlconfig", "cookie", "cookie-on-stdin", "authenticate",
    "cookieonly", "printcookie", "dump-http-traffic", "key-password-from-fsid", "mca-certificate",
    "mca-key", "mca-key-password", "version", "help",
];

// ---------------------------------------------------------------------------
// Validation
// ---------------------------------------------------------------------------

/// Rejects control characters and the config file comment marker.
fn text_ok(label: &str, value: &str, max: usize) -> Result<(), String> {
    if value.len() > max {
        return Err(format!("{label} is too long"));
    }
    if value.trim() != value {
        return Err(format!("{label} must not start or end with spaces"));
    }
    if value.chars().any(|r| (r as u32) < 0x20 || r as u32 == 0x7f || r == '#') {
        return Err(format!("{label} contains an unsupported character"));
    }
    Ok(())
}

fn range_ok(label: &str, value: i64, low: i64, high: i64) -> Result<(), String> {
    if value != 0 && (value < low || value > high) {
        return Err(format!("{label} must be between {low} and {high}"));
    }
    Ok(())
}

/// Validates a profile and returns the cleaned form.
fn normalize(mut p: Profile) -> Result<Profile, String> {
    if !valid_interface(&p.name) {
        return Err(NAME_ERR.into());
    }
    p.server = p.server.trim().to_string();
    if !server_pattern(&p.server) {
        return Err("server must be a host name or URL such as vpn.example.com or https://vpn.example.com:8443/group".into());
    }
    if p.protocol.is_empty() {
        p.protocol = "anyconnect".into();
    }
    if !choice(&p.protocol, PROTOCOLS) {
        return Err("unsupported protocol".into());
    }
    for (label, field) in [
        ("username", &p.username),
        ("group", &p.auth_group),
        ("usergroup", &p.user_group),
        ("user agent", &p.user_agent),
        ("version string", &p.version_string),
        ("local hostname", &p.local_hostname),
    ] {
        text_ok(label, field, 256)?;
    }
    if !choice(&p.os, OS_NAMES) {
        return Err("unsupported OS name".into());
    }
    if !p.sni.is_empty() && !host_pattern(&p.sni) {
        return Err("SNI must be a host name".into());
    }
    if !p.resolve.is_empty() && !resolve_pattern(&p.resolve) {
        return Err("resolve must look like HOST:IP".into());
    }
    let mut certs = Vec::new();
    for line in p.server_certs.split('\n') {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if !fingerprint_pattern(line) {
            return Err(format!("invalid server certificate pin: {line}"));
        }
        certs.push(line);
    }
    p.server_certs = certs.join("\n");
    if !choice(&p.token_mode, &["", "totp", "hotp"]) {
        return Err("token mode must be totp or hotp".into());
    }
    if !p.dtls_ciphers.is_empty() && !cipher_pattern(&p.dtls_ciphers) {
        return Err("DTLS cipher list contains unsupported characters".into());
    }
    range_ok("base MTU", p.base_mtu, 576, 9000)?;
    range_ok("MTU", p.mtu, 576, 9000)?;
    range_ok("force DPD", p.force_dpd, 1, 3600)?;
    range_ok("force trojan", p.force_trojan, 1, 86400)?;
    range_ok("reconnect timeout", p.reconnect_timeout, 1, 86400)?;
    p.extra = extra_lines(&p.extra)?.join("\n");
    Ok(p)
}

/// Validates the free form option list: one long option per line, with or
/// without leading dashes, optional `=value`.
fn extra_lines(text: &str) -> Result<Vec<String>, String> {
    let mut lines = Vec::new();
    for raw in text.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw).trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if !line.starts_with("--") && line.starts_with('-') {
            return Err(format!("short options are not accepted: {line}"));
        }
        let line = line.strip_prefix("--").unwrap_or(line);
        let (name, value) = match line.split_once('=') {
            Some(pair) => pair,
            None => line.split_once(' ').unwrap_or((line, "")),
        };
        let (name, value) = (name.trim(), value.trim());
        let known = KNOWN_OPTIONS.iter().find(|(n, _)| *n == name);
        match known {
            None => return Err(format!("unknown option: {name}")),
            Some(_) if FORBIDDEN_OPTIONS.contains(&name) => return Err(format!("option not allowed here: {name}")),
            Some(_) if MANAGED_OPTIONS.contains(&name) => return Err(format!("{name} is managed by the profile fields")),
            Some((_, true)) if value.is_empty() => return Err(format!("{name} needs a value")),
            Some((_, false)) if !value.is_empty() => return Err(format!("{name} takes no value")),
            Some(_) => {}
        }
        text_ok(&format!("option {name}"), value, 512)?;
        lines.push(if value.is_empty() { name.to_string() } else { format!("{name}={value}") });
    }
    if lines.len() > 40 {
        return Err("too many extra options".into());
    }
    Ok(lines)
}

fn parse_int(label: &str, value: &str) -> Result<i64, String> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(0);
    }
    match value.parse::<i64>() {
        Ok(n) if n >= 0 => Ok(n),
        _ => Err(format!("{label} must be a whole number")),
    }
}

fn profile_from_params(request: &ActionRequest) -> Result<Profile, String> {
    let p = |k: &str| request.p(k).to_string();
    let flag = |k: &str| request.p(k) == "true";
    Ok(Profile {
        name: p("name"),
        server: p("server"),
        protocol: p("protocol"),
        username: p("username"),
        auth_group: p("authGroup"),
        user_group: p("userGroup"),
        sni: p("sni"),
        resolve: p("resolve"),
        server_certs: p("serverCerts"),
        no_system_trust: flag("noSystemTrust"),
        token_mode: p("tokenMode"),
        user_agent: p("userAgent"),
        os: p("os"),
        version_string: p("versionString"),
        local_hostname: p("localHostname"),
        no_dtls: flag("noDtls"),
        dtls_ciphers: p("dtlsCiphers"),
        no_http_keepalive: flag("noHttpKeepalive"),
        allow_insecure_crypto: flag("allowInsecureCrypto"),
        pfs: flag("pfs"),
        route_self: flag("routeSelf"),
        extra: p("extra"),
        base_mtu: parse_int("base MTU", request.p("baseMtu"))?,
        mtu: parse_int("MTU", request.p("mtu"))?,
        force_dpd: parse_int("force DPD", request.p("forceDpd"))?,
        force_trojan: parse_int("force trojan", request.p("forceTrojan"))?,
        reconnect_timeout: parse_int("reconnect timeout", request.p("reconnectTimeout"))?,
    })
}

// ---------------------------------------------------------------------------
// Rendering
// ---------------------------------------------------------------------------

/// Renders the `openconnect --config` file. Secrets in files are referenced by
/// path; the key passphrase (no `@file` support) lives in this 0600 file.
fn render_config(paths: &Paths, p: &Profile, key_password: &str) -> String {
    let mut b = String::new();
    let add = |b: &mut String, key: &str, value: &str| {
        if !value.is_empty() {
            b.push_str(&format!("{key}={value}\n"));
        }
    };
    let flag = |b: &mut String, key: &str, on: bool| {
        if on {
            b.push_str(key);
            b.push('\n');
        }
    };
    let num = |b: &mut String, key: &str, n: i64| {
        if n > 0 {
            b.push_str(&format!("{key}={n}\n"));
        }
    };
    b.push_str("# Generated by OpenStick Console. Edit the profile in the web UI instead.\n");
    add(&mut b, "server", &p.server);
    add(&mut b, "protocol", &p.protocol);
    add(&mut b, "user", &p.username);
    add(&mut b, "authgroup", &p.auth_group);
    add(&mut b, "usergroup", &p.user_group);
    add(&mut b, "sni", &p.sni);
    add(&mut b, "resolve", &p.resolve);
    for pin in p.server_certs.split('\n') {
        add(&mut b, "servercert", pin);
    }
    flag(&mut b, "no-system-trust", p.no_system_trust);
    if !p.token_mode.is_empty() {
        add(&mut b, "token-mode", &p.token_mode);
        add(&mut b, "token-secret", &format!("@{}", paths.file(&p.name, "token").display()));
    }
    for (file, key) in [("client.crt", "certificate"), ("client.key", "sslkey"), ("ca.pem", "cafile")] {
        let path = paths.dir(&p.name).join(file);
        if path.exists() {
            add(&mut b, key, &path.to_string_lossy());
        }
    }
    add(&mut b, "key-password", key_password);
    add(&mut b, "useragent", &p.user_agent);
    add(&mut b, "os", &p.os);
    add(&mut b, "version-string", &p.version_string);
    add(&mut b, "local-hostname", &p.local_hostname);
    flag(&mut b, "no-dtls", p.no_dtls);
    add(&mut b, "dtls-ciphers", &p.dtls_ciphers);
    num(&mut b, "base-mtu", p.base_mtu);
    num(&mut b, "mtu", p.mtu);
    num(&mut b, "force-dpd", p.force_dpd);
    num(&mut b, "force-trojan", p.force_trojan);
    num(&mut b, "reconnect-timeout", p.reconnect_timeout);
    flag(&mut b, "no-http-keepalive", p.no_http_keepalive);
    flag(&mut b, "allow-insecure-crypto", p.allow_insecure_crypto);
    flag(&mut b, "pfs", p.pfs);
    // Policy routing and NAT are IPv4 only.
    b.push_str("disable-ipv6\n");
    if !p.extra.is_empty() {
        b.push_str(&p.extra);
        b.push('\n');
    }
    b
}

fn render_env(p: &Profile) -> String {
    format!("OC_ROUTE_SELF={}\n", if p.route_self { "1" } else { "0" })
}

// ---------------------------------------------------------------------------
// Profile store
// ---------------------------------------------------------------------------

fn load(app: &App, name: &str) -> Result<Profile, String> {
    let data = fs::read(profile_dir(app).join(format!("{name}.json"))).map_err(|e| e.to_string())?;
    serde_json::from_slice(&data).map_err(|e| e.to_string())
}

fn list(app: &App) -> Vec<Profile> {
    let pattern = format!("{}/*.json", profile_dir(app).display());
    let mut profiles: Vec<Profile> = glob(&pattern)
        .iter()
        .filter_map(|path| {
            let name = Path::new(path).file_name()?.to_str()?.strip_suffix(".json")?.to_string();
            if !valid_interface(&name) {
                return None;
            }
            load(app, &name).ok()
        })
        .collect();
    profiles.sort_by(|a, b| a.name.cmp(&b.name));
    profiles
}

/// `ocExists`: the file exists and is not empty.
fn exists(path: impl AsRef<Path>) -> bool {
    fs::metadata(path).map(|m| m.len() > 0).unwrap_or(false)
}

async fn view(paths: &Paths, p: Profile) -> ProfileView {
    let name = p.name.clone();
    ProfileView {
        has_password: exists(paths.file(&name, "passwd")) && !read_text(paths.file(&name, "passwd")).trim().is_empty(),
        has_token_secret: exists(paths.file(&name, "token")),
        has_key_password: read_text(paths.file(&name, "conf")).contains("\nkey-password="),
        has_cert: exists(paths.dir(&name).join("client.crt")),
        has_key: exists(paths.dir(&name).join("client.key")),
        has_ca: exists(paths.dir(&name).join("ca.pem")),
        enabled: output("systemctl", &["is-enabled", &unit_name(&name)]).await == "enabled",
        profile: p,
    }
}

fn write_secret(path: &Path, data: &[u8]) -> Result<(), String> {
    atomic_write(path, data, 0o600).map_err(|e| e.to_string())
}

fn mkdir_all(path: &Path) -> Result<(), String> {
    fs::DirBuilder::new().recursive(true).mode(0o700).create(path).map_err(|e| path_err("mkdir", &path.to_string_lossy(), &e))
}

/// Installs the unit template and wrapper when missing or outdated.
async fn ensure_files(paths: &Paths) -> Result<(), String> {
    let mut changed = false;
    for (path, data, mode) in [(&paths.wrapper, WRAPPER_SCRIPT, 0o755), (&paths.unit, UNIT_TEMPLATE, 0o644)] {
        if fs::read(path).map(|c| c == data.as_bytes()).unwrap_or(false) {
            continue;
        }
        if let Some(parent) = path.parent() {
            fs::DirBuilder::new().recursive(true).mode(0o755).create(parent).map_err(|e| path_err("mkdir", &parent.to_string_lossy(), &e))?;
        }
        atomic_write(path, data.as_bytes(), mode).map_err(|e| e.to_string())?;
        if *path == paths.unit {
            changed = true;
        }
    }
    if changed && paths.reload {
        let _ = run("systemctl", &["daemon-reload"]).await;
    }
    Ok(())
}

fn decode_file(label: &str, data: &str) -> Result<Vec<u8>, String> {
    // Go's StdEncoding ignores CR and LF and accepts non zero trailing bits.
    let engine = GeneralPurpose::new(
        &alphabet::STANDARD,
        GeneralPurposeConfig::new().with_decode_allow_trailing_bits(true).with_decode_padding_mode(DecodePaddingMode::RequireCanonical),
    );
    let cleaned: String = data.trim().chars().filter(|c| *c != '\r' && *c != '\n').collect();
    match engine.decode(cleaned) {
        Ok(raw) if !raw.is_empty() => Ok(raw),
        _ => Err(format!("{label} upload is not valid")),
    }
}

async fn save(app: &App, request: &ActionRequest) -> Result<(), String> {
    let paths = paths(app);
    let profile = normalize(profile_from_params(request)?)?;
    let cleared: Vec<String> = request.p("clear").split(',').map(|s| s.trim().to_string()).collect();
    let cleared = |item: &str| cleared.iter().any(|c| c == item);
    for (label, value) in [("password", request.p("password")), ("key passphrase", request.p("keyPassword")), ("token secret", request.p("tokenSecret"))] {
        if value.len() > 512 || value.contains(['\0', '\r', '\n']) {
            return Err(format!("{label} contains unsupported characters or is too long"));
        }
    }
    let key_password_param = request.p("keyPassword");
    if key_password_param.contains('#') || key_password_param.trim() != key_password_param {
        return Err("key passphrase must not contain '#' or start or end with spaces".into());
    }
    let mut uploads: HashMap<&str, Vec<u8>> = HashMap::new();
    for (key, label) in [("certData", "client certificate"), ("keyData", "private key"), ("caData", "CA certificate")] {
        if !request.p(key).is_empty() {
            uploads.insert(key, decode_file(label, request.p(key))?);
        }
    }
    let name = profile.name.clone();
    if !profile.token_mode.is_empty() && request.p("tokenSecret").is_empty() && !exists(paths.file(&name, "token")) {
        return Err("token secret is required when a token mode is selected".into());
    }
    ensure_files(&paths).await?;
    for dir in [paths.config_dir.clone(), paths.dir(&name), profile_dir(app)] {
        mkdir_all(&dir)?;
    }
    for (key, file) in [("certData", "client.crt"), ("keyData", "client.key"), ("caData", "ca.pem")] {
        if let Some(raw) = uploads.get(key) {
            write_secret(&paths.dir(&name).join(file), raw)?;
        }
    }
    for (key, file) in [("cert", "client.crt"), ("key", "client.key"), ("ca", "ca.pem")] {
        if cleared(key) {
            let _ = fs::remove_file(paths.dir(&name).join(file));
        }
    }
    // Passwords: an empty value keeps the stored secret; "clear" removes it.
    let passwd = paths.file(&name, "passwd");
    if !request.p("password").is_empty() {
        write_secret(&passwd, format!("{}\n", request.p("password")).as_bytes())?;
    } else if cleared("password") || !exists(&passwd) {
        write_secret(&passwd, b"")?;
    }
    let token = paths.file(&name, "token");
    if !request.p("tokenSecret").is_empty() {
        write_secret(&token, format!("{}\n", request.p("tokenSecret")).as_bytes())?;
    } else if cleared("tokenSecret") || profile.token_mode.is_empty() {
        let _ = fs::remove_file(&token);
    }
    let mut key_password = key_password_param.to_string();
    if key_password.is_empty() && !cleared("keyPassword") {
        for line in read_text(paths.file(&name, "conf")).split('\n') {
            if let Some(value) = line.strip_prefix("key-password=") {
                key_password = value.to_string();
            }
        }
    }
    write_secret(&paths.file(&name, "conf"), render_config(&paths, &profile, &key_password).as_bytes())?;
    write_secret(&paths.file(&name, "env"), render_env(&profile).as_bytes())?;
    let data = serde_json::to_vec_pretty(&profile).map_err(|e| e.to_string())?;
    write_secret(&profile_dir(app).join(format!("{name}.json")), &data)
}

// ---------------------------------------------------------------------------
// Actions
// ---------------------------------------------------------------------------

/// Profile names whose unit is active, activating or failed.
async fn active_units() -> Vec<String> {
    let out = output("systemctl", &["list-units", "openstick-openconnect@*.service", "--all", "--plain", "--no-legend", "--no-pager"]).await;
    let mut names = Vec::new();
    for line in clean_lines(&out) {
        let fields: Vec<&str> = line.trim_start_matches(['●', '*', ' ']).split_whitespace().collect();
        if fields.len() < 3 || fields[2] == "inactive" {
            continue;
        }
        let name = fields[0].strip_prefix("openstick-openconnect@").unwrap_or(fields[0]);
        let name = name.strip_suffix(".service").unwrap_or(name);
        if valid_interface(name) {
            names.push(name.to_string());
        }
    }
    names
}

async fn v2raya_active() -> bool {
    output("systemctl", &["is-active", "openstick-v2raya.service"]).await == "active"
}

fn installed() -> Result<(), String> {
    if fs::metadata(BINARY).is_err() {
        return Err("openconnect is not installed. Install the openconnect and vpnc-scripts packages first".into());
    }
    if fs::metadata(VPNC).is_err() {
        return Err("vpnc-scripts is not installed. Install the vpnc-scripts package first".into());
    }
    Ok(())
}

/// `openconnect.*` actions (called from `actions::plan`). Return the job steps.
pub async fn action(app: &Arc<App>, request: &ActionRequest) -> Plan {
    if request.action == "openconnect.setclock" {
        return set_clock_steps(request.p("epoch"));
    }
    let name = request.p("name").to_string();
    if !valid_interface(&name) {
        return Err(NAME_ERR.into());
    }
    let paths = paths(app);
    match request.action.as_str() {
        "openconnect.save" => save(app, request).await.map(|_| vec![]),
        "openconnect.up" => {
            let profile = load(app, &name).map_err(|_| "unknown profile".to_string())?;
            installed()?;
            if v2raya_active().await {
                return Err(V2RAYA_ERR.into());
            }
            if let Some(active) = active_units().await.first() {
                return Err(format!("profile {active} is already running; disconnect it first (only one OpenConnect profile can be up)"));
            }
            ensure_files(&paths).await?;
            Ok(vec![
                Step::cmd_owned("systemctl", vec!["start".into(), "--no-block".into(), unit_name(&name)]),
                Step::func(&format!("Wait for the tunnel to come up ({})", profile.server), move |ctx| wait(ctx, paths, name)),
            ])
        }
        "openconnect.down" => {
            let unit = unit_name(&name);
            Ok(vec![
                Step::cmd_owned("systemctl", vec!["stop".into(), unit.clone()]),
                Step::func("Clear failed state", move |_| async move {
                    let _ = run("systemctl", &["reset-failed", &unit]).await;
                    Ok(())
                }),
            ])
        }
        "openconnect.enable" => {
            load(app, &name).map_err(|_| "unknown profile".to_string())?;
            installed()?;
            if v2raya_active().await || output("systemctl", &["is-enabled", "openstick-v2raya.service"]).await == "enabled" {
                return Err(V2RAYA_ERR.into());
            }
            ensure_files(&paths).await?;
            // A single profile may autostart.
            let mut steps: Vec<Step> = list(app)
                .into_iter()
                .filter(|other| other.name != name)
                .map(|other| Step::cmd_owned("systemctl", vec!["disable".into(), unit_name(&other.name)]))
                .collect();
            steps.push(Step::cmd_owned("systemctl", vec!["enable".into(), unit_name(&name)]));
            Ok(steps)
        }
        "openconnect.disable" => Ok(vec![Step::cmd_owned("systemctl", vec!["disable".into(), unit_name(&name)])]),
        "openconnect.delete" => {
            load(app, &name).map_err(|_| "unknown profile".to_string())?;
            if active_units().await.contains(&name) {
                return Err("disconnect the profile before deleting it".into());
            }
            if output("systemctl", &["is-enabled", &unit_name(&name)]).await == "enabled" {
                return Err("disable autostart before deleting the profile".into());
            }
            for ext in ["conf", "env", "passwd", "token"] {
                let _ = fs::remove_file(paths.file(&name, ext));
            }
            let _ = fs::remove_dir_all(paths.dir(&name));
            let json = profile_dir(app).join(format!("{name}.json"));
            fs::remove_file(&json).map_err(|e| path_err("remove", &json.to_string_lossy(), &e))?;
            Ok(vec![])
        }
        _ => Err(ERR_UNKNOWN_ACTION.into()),
    }
}

async fn unit_props(unit: &str) -> HashMap<String, String> {
    parse_kv(&output("systemctl", &["show", unit, "-p", "ActiveState", "-p", "SubState", "-p", "Result", "-p", "ActiveEnterTimestampMonotonic"]).await)
}

/// A unit that failed, including one that Restart=on-failure has parked in
/// auto-restart, which `systemctl is-active` calls "activating".
fn unit_failed(props: &HashMap<String, String>) -> bool {
    let p = |k: &str| props.get(k).map(String::as_str).unwrap_or("");
    p("ActiveState") == "failed" || (p("SubState") == "auto-restart" && !p("Result").is_empty() && p("Result") != "success")
}

/// Follows a start request until the tunnel has an address, the unit fails, or
/// 45 seconds pass. It is a job step, so it only runs on demand.
async fn wait(ctx: crate::exec::JobCtx, paths: Paths, name: String) -> Result<(), String> {
    let unit = unit_name(&name);
    let deadline = tokio::time::Instant::now() + Duration::from_secs(45);
    while tokio::time::Instant::now() < deadline {
        // The wrapper writes its status file after routes, rules and nft are in place.
        let ip = tunnel_address().await;
        if !ip.is_empty() && exists(&paths.status) {
            ctx.out.write_str(&format!("Connected, tunnel address {ip}\n"));
            return Ok(());
        }
        let props = unit_props(&unit).await;
        if unit_failed(&props) || props.get("ActiveState").map(String::as_str) == Some("inactive") {
            ctx.out.write_str(&format!("{}\n", output("journalctl", &["--no-pager", "-n", "12", "-o", "cat", "-u", &unit]).await));
            // Stop the retry loop so a wrong password or certificate does
            // not hit the server every 30 seconds.
            let _ = run("systemctl", &["stop", &unit]).await;
            return Err("the VPN did not connect; see the log above".into());
        }
        tokio::select! {
            _ = ctx.cancel.cancelled() => return Err("context canceled".into()),
            _ = tokio::time::sleep(Duration::from_secs(1)) => {}
        }
    }
    ctx.out.write_str(&format!("{}\n", output("journalctl", &["--no-pager", "-n", "12", "-o", "cat", "-u", &unit]).await));
    let _ = run("systemctl", &["stop", &unit]).await;
    Err("the VPN did not connect within 45 seconds and was stopped; check the log and the device clock".into())
}

async fn tunnel_address() -> String {
    let out = output("ip", &["-4", "-o", "addr", "show", "dev", TUNNEL]).await;
    let fields: Vec<&str> = out.split_whitespace().collect();
    for (i, f) in fields.iter().enumerate() {
        if *f == "inet" && i + 1 < fields.len() {
            return fields[i + 1].split('/').next().unwrap_or("").to_string();
        }
    }
    String::new()
}

// ---------------------------------------------------------------------------
// Status and data
// ---------------------------------------------------------------------------

#[derive(Serialize)]
struct Status {
    profile: String,
    state: String,
    detail: String,
    server: String,
    ip: String,
    transport: String,
    uptime: i64,
    rx: u64,
    tx: u64,
    dns: Option<Vec<String>>,
    scope: String,
    lan: Option<Vec<String>>,
}

/// `DTLS( \+ \w+)? connected`: "DTLS connected" and, with compression, "DTLS + LZ4 connected".
fn dtls_up(line: &str) -> bool {
    let mut from = 0;
    while let Some(i) = line[from..].find("DTLS") {
        let rest = &line[from + i + 4..];
        if rest.starts_with(" connected") {
            return true;
        }
        if let Some(word) = rest.strip_prefix(" + ") {
            let n = word.bytes().take_while(|c| c.is_ascii_alphanumeric() || *c == b'_').count();
            if n > 0 && word[n..].starts_with(" connected") {
                return true;
            }
        }
        from += i + 4;
    }
    false
}

/// Reads the transport that the last connection settled on from the openconnect log.
fn transport(lines: &[String]) -> String {
    let mut transport = "";
    for line in lines {
        if line.contains("Connected as ") || line.contains("Configured as ") {
            // "Configured as 10.0.0.2, with SSL connected and DTLS connected"
            transport = "TLS";
            if dtls_up(line) {
                transport = "DTLS";
            } else if line.contains("ESP connected") || line.contains("using ESP") {
                transport = "ESP";
            }
        } else if line.contains("Established DTLS connection") {
            transport = "DTLS";
        } else if line.contains("ESP session established") {
            transport = "ESP";
        }
    }
    transport.to_string()
}

fn parse_kv(text: &str) -> HashMap<String, String> {
    text.split('\n').filter_map(|line| line.split_once('=')).map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

async fn status(paths: &Paths, profiles: &[Profile]) -> (Status, Option<Vec<String>>) {
    let mut status = Status {
        profile: String::new(),
        state: "inactive".into(),
        detail: String::new(),
        server: String::new(),
        ip: String::new(),
        transport: String::new(),
        uptime: 0,
        rx: 0,
        tx: 0,
        dns: None,
        scope: String::new(),
        lan: None,
    };
    let active = active_units().await;
    let Some(first) = active.first() else { return (status, None) };
    status.profile = first.clone();
    if let Some(p) = profiles.iter().find(|p| p.name == status.profile) {
        status.server = p.server.clone();
    }
    let unit = unit_name(&status.profile);
    let props = unit_props(&unit).await;
    let prop = |k: &str| props.get(k).cloned().unwrap_or_default();
    let mut logs = clean_lines(&output("journalctl", &["--no-pager", "-n", "300", "-o", "cat", "-u", &unit]).await);
    status.ip = tunnel_address().await;
    if unit_failed(&props) {
        status.state = "failed".into();
        status.detail = prop("Result");
    } else if !status.ip.is_empty() && exists(&paths.status) && prop("ActiveState") == "active" {
        status.state = "connected".into();
    } else {
        status.state = "connecting".into();
    }
    if status.state == "failed" || status.state == "connecting" {
        for line in logs.iter().rev() {
            if line.contains("ailed") || line.contains("rror") || line.contains("openstick-openconnect:") {
                status.detail = line.clone();
                break;
            }
        }
    }
    if status.state == "connected" {
        status.transport = transport(&logs);
        if let Ok(micro) = prop("ActiveEnterTimestampMonotonic").parse::<i64>() {
            if micro > 0 {
                if let Some(first) = read_text("/proc/uptime").split_whitespace().next() {
                    status.uptime = number(first) as i64 - micro / 1_000_000;
                }
            }
        }
        status.rx = number(&read_text(format!("/sys/class/net/{TUNNEL}/statistics/rx_bytes"))) as u64;
        status.tx = number(&read_text(format!("/sys/class/net/{TUNNEL}/statistics/tx_bytes"))) as u64;
        let hook = parse_kv(&read_text(&paths.status));
        status.scope = match hook.get("mode").map(String::as_str) {
            Some("lan") => "lan".into(),
            Some("self") => "self".into(),
            _ => String::new(),
        };
        let fields = |k: &str| hook.get(k).map(|v| v.split_whitespace().map(String::from).collect()).unwrap_or_default();
        status.dns = Some(fields("dns"));
        status.lan = Some(fields("lan"));
    }
    if logs.len() > 100 {
        logs = logs.split_off(logs.len() - 100);
    }
    (status, Some(logs))
}

#[derive(Serialize)]
struct Clock {
    #[serde(rename = "deviceTime")]
    device_time: i64,
    #[serde(rename = "ntpSynced")]
    ntp_synced: bool,
}

/// Field order is the key order of Go's map encoding (sorted).
#[derive(Serialize)]
struct Data {
    clock: Clock,
    #[serde(rename = "installHint")]
    install_hint: &'static str,
    installed: bool,
    #[serde(rename = "lanFound")]
    lan_found: Vec<String>,
    logs: Option<Vec<String>>,
    profiles: Vec<ProfileView>,
    status: Status,
    #[serde(rename = "v2rayaActive")]
    v2raya_active: bool,
}

/// `GET /api/openconnect` (Go `openconnectData`).
pub async fn data(app: &Arc<App>, rq: Rq) -> Resp {
    let paths = paths(app);
    let profiles = list(app);
    let mut views = Vec::with_capacity(profiles.len());
    for p in profiles.iter().cloned() {
        views.push(view(&paths, p).await);
    }
    let (status, mut logs) = status(&paths, &profiles).await;
    // Logs of an idle profile on request, so a failed attempt stays readable.
    let name = rq.query("profile");
    if logs.is_none() && valid_interface(&name) {
        logs = Some(clean_lines(&output("journalctl", &["--no-pager", "-n", "100", "-o", "cat", "-u", &unit_name(&name)]).await));
    }
    let mut lan = Vec::new();
    let (out, res) = command(&Cancel::new(), None, WRAPPER_SCRIPT, "sh", &["-s", "lan-ifaces"]).await;
    if res.is_ok() {
        lan = clean_lines(&out);
    }
    respond(&Data {
        clock: Clock {
            device_time: crate::util::Time::now().secs,
            ntp_synced: output("timedatectl", &["show", "-p", "NTPSynchronized", "--value"]).await == "yes",
        },
        install_hint: "apt install openconnect vpnc-scripts",
        installed: installed().is_ok(),
        lan_found: lan,
        logs,
        profiles: views,
        status,
        v2raya_active: v2raya_active().await,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn unit_failed_detects_auto_restart() {
        let m = |pairs: &[(&str, &str)]| pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<HashMap<_, _>>();
        assert!(unit_failed(&m(&[("ActiveState", "failed"), ("Result", "exit-code")])));
        assert!(unit_failed(&m(&[("ActiveState", "activating"), ("SubState", "auto-restart"), ("Result", "exit-code")])));
        assert!(!unit_failed(&m(&[("ActiveState", "activating"), ("SubState", "start"), ("Result", "success")])));
        assert!(!unit_failed(&m(&[("ActiveState", "active"), ("SubState", "running"), ("Result", "success")])));
    }

    use super::*;
    use crate::test_support::test_app_in;
    use std::os::unix::fs::PermissionsExt;

    /// Redirects every system path into a temp dir (Go `ocTestEnv`).
    fn test_env() -> (Arc<App>, Paths) {
        let dir = tempfile::tempdir().unwrap().keep();
        let state = dir.join("state");
        let paths = Paths {
            config_dir: dir.join("etc"),
            unit: dir.join("unit").join("openstick-openconnect@.service"),
            wrapper: dir.join("lib").join("vpnc-wrapper"),
            status: dir.join("run").join("status"),
            reload: false,
        };
        TEST_PATHS.lock().unwrap().push((state.clone(), paths.clone()));
        (test_app_in(state.to_str().unwrap()), paths)
    }

    fn req(action: &str, params: &[(&str, &str)]) -> ActionRequest {
        ActionRequest::new(action, params)
    }

    fn mode(path: impl AsRef<Path>) -> u32 {
        fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn extra_options() {
        let good = "--no-proxy\nproxy-auth=basic\n# comment\n\n--queue-len 64\nverbose";
        let lines = extra_lines(good).unwrap();
        assert!(lines.len() == 4 && lines[2] == "queue-len=64", "lines {lines:?}");
        for bad in [
            "--script=/tmp/x", "setuid=root", "config=/etc/passwd", "csd-wrapper=/bin/sh", "--bogus", "-s /bin/sh",
            "no-proxy=1", "queue-len", "user=admin", "sni=a.b", "pid-file=/etc/x", "xmlconfig=/etc/shadow",
            "proxy=http://a\nscript=x",
        ] {
            assert!(extra_lines(bad).is_err(), "expected rejection of {bad:?}");
        }
    }

    #[test]
    fn normalize_rejects_invalid_profiles() {
        let base = Profile { name: "work".into(), server: "vpn.example.com".into(), protocol: "anyconnect".into(), ..Default::default() };
        normalize(base.clone()).unwrap();
        type Mutation = Box<dyn Fn(&mut Profile)>;
        let cases: Vec<(&str, Mutation)> = vec![
            ("name", Box::new(|p| p.name = "../x".into())),
            ("server", Box::new(|p| p.server = "a b".into())),
            ("protocol", Box::new(|p| p.protocol = "ssh".into())),
            ("newline", Box::new(|p| p.username = "a\nscript=/bin/sh".into())),
            ("hash", Box::new(|p| p.user_agent = "x # y".into())),
            ("os", Box::new(|p| p.os = "plan9".into())),
            ("sni", Box::new(|p| p.sni = "a b".into())),
            ("resolve", Box::new(|p| p.resolve = "host".into())),
            ("pin", Box::new(|p| p.server_certs = "nonsense".into())),
            ("mtu", Box::new(|p| p.mtu = 100)),
            ("token", Box::new(|p| p.token_mode = "rsa".into())),
            ("ciphers", Box::new(|p| p.dtls_ciphers = "a b;rm".into())),
            ("extra", Box::new(|p| p.extra = "script=x".into())),
            ("reconnect", Box::new(|p| p.reconnect_timeout = 999999)),
        ];
        for (label, mutate) in cases {
            let mut p = base.clone();
            mutate(&mut p);
            assert!(normalize(p).is_err(), "{label}: expected error");
        }
    }

    #[test]
    fn patterns_match_the_go_regular_expressions() {
        for ok in ["vpn.example.com", "https://vpn.example.com:4443", "http://[::1]:8443/group", "vpn.example.com/a/b%20c", "https://x/", "https://", "https:///x"] {
            assert!(server_pattern(ok), "{ok}");
        }
        for bad in ["", "a b", "vpn.example.com/a b", "vpn?x", &"a".repeat(254)] {
            assert!(!server_pattern(bad), "{bad}");
        }
        assert!(host_pattern("a") && host_pattern("a.b-c") && !host_pattern("-a") && !host_pattern("a-") && !host_pattern("a b") && !host_pattern(&"a".repeat(254)));
        assert!(resolve_pattern("vpn.example.com:203.0.113.5") && resolve_pattern("h:::1") && !resolve_pattern("host") && !resolve_pattern("h:1") && !resolve_pattern(":1.2"));
        assert!(fingerprint_pattern("pin-sha256:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=") && fingerprint_pattern(&"AB:".repeat(10)) && !fingerprint_pattern("pin-sha256:short"));
        assert!(fingerprint_pattern(&format!("sha256:{}", "ab".repeat(32))) && fingerprint_pattern(&format!("sha1:{}", "AB".repeat(20))));
        assert!(!fingerprint_pattern("sha256:xyz") && !fingerprint_pattern(&format!("md5:{}", "ab".repeat(16))) && !fingerprint_pattern("sha256:"));
        assert!(cipher_pattern("DTLS_AES-256+X:!Y@=.") && !cipher_pattern("a b") && !cipher_pattern(""));
    }

    #[tokio::test]
    async fn save_and_render() {
        let (app, paths) = test_env();
        let cert = base64::engine::general_purpose::STANDARD.encode("CERT");
        let mut params = vec![
            ("name", "work"), ("server", "https://vpn.example.com:4443"), ("protocol", "anyconnect"),
            ("username", "alice"), ("sni", "front.example.com"), ("resolve", "vpn.example.com:203.0.113.5"),
            ("serverCerts", "pin-sha256:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=\n"), ("userAgent", "AnyConnect Linux 5.0"),
            ("noDtls", "true"), ("mtu", "1300"), ("tokenMode", "totp"), ("tokenSecret", "JBSWY3DPEHPK3PXP"),
            ("password", "s3cret"), ("keyPassword", "kp"), ("extra", "no-proxy"), ("certData", cert.as_str()), ("routeSelf", "true"),
        ];
        action(&app, &req("openconnect.save", &params)).await.unwrap();
        let conf = read_text(paths.file("work", "conf")) + "\n";
        let token_ref = format!("token-secret=@{}", paths.file("work", "token").display());
        let cert_ref = format!("certificate={}", paths.dir("work").join("client.crt").display());
        for want in [
            "server=https://vpn.example.com:4443\n", "user=alice\n", "sni=front.example.com\n",
            "resolve=vpn.example.com:203.0.113.5\n", "servercert=pin-sha256:", "no-dtls\n", "mtu=1300\n",
            "token-mode=totp\n", token_ref.as_str(), "key-password=kp", "useragent=AnyConnect Linux 5.0\n",
            cert_ref.as_str(), "disable-ipv6\n", "no-proxy\n",
        ] {
            assert!(conf.contains(want), "config missing {want:?}\n{conf}");
        }
        assert!(!conf.contains("s3cret") && !conf.contains("JBSWY3"), "password or token secret leaked into the config");
        let json_path = profile_dir(&app).join("work.json");
        for path in [paths.file("work", "conf"), paths.file("work", "passwd"), paths.file("work", "token"), paths.file("work", "env"), paths.dir("work").join("client.crt"), json_path.clone()] {
            assert_eq!(mode(&path), 0o600, "{}", path.display());
        }
        assert_eq!(read_text(paths.file("work", "passwd")), "s3cret");
        assert_eq!(read_text(paths.file("work", "env")), "OC_ROUTE_SELF=1");
        let secret_json = read_text(&json_path);
        assert!(!secret_json.contains("s3cret") && !secret_json.contains("JBSWY3") && !secret_json.contains("kp\""), "secret leaked into the profile JSON");
        let v = view(&paths, list(&app).remove(0)).await;
        assert!(v.has_password && v.has_token_secret && v.has_key_password && v.has_cert && !v.has_key, "redacted view wrong");
        // Saving again with empty secrets keeps them; clear removes them.
        for (k, v) in params.iter_mut() {
            if ["password", "tokenSecret", "keyPassword", "certData"].contains(k) {
                *v = "";
            }
            if *k == "routeSelf" {
                *v = "false";
            }
        }
        action(&app, &req("openconnect.save", &params)).await.unwrap();
        assert!(
            read_text(paths.file("work", "passwd")) == "s3cret" && read_text(paths.file("work", "conf")).contains("key-password=kp") && read_text(paths.file("work", "env")) == "OC_ROUTE_SELF=0",
            "blank secret fields must keep stored secrets"
        );
        params.push(("clear", "password,keyPassword,cert"));
        action(&app, &req("openconnect.save", &params)).await.unwrap();
        let v = view(&paths, list(&app).remove(0)).await;
        assert!(!v.has_password && !v.has_key_password && !v.has_cert && v.has_token_secret, "clear failed");
        // Installed unit and wrapper match the embedded copies.
        assert_eq!(fs::read_to_string(&paths.unit).unwrap(), UNIT_TEMPLATE, "unit not installed");
        assert_eq!(mode(&paths.wrapper), 0o755, "wrapper not installed executable");
        assert_eq!(fs::read_to_string(&paths.wrapper).unwrap(), WRAPPER_SCRIPT);
    }

    #[tokio::test]
    async fn save_rejects_bad_input() {
        let (app, _) = test_env();
        for (label, key, value) in [
            ("token without secret", "tokenMode", "totp"),
            ("password newline", "password", "a\nb"),
            ("key hash", "keyPassword", "a#b"),
            ("bad upload", "certData", "!!!"),
            ("bad number", "mtu", "abc"),
        ] {
            let result = action(&app, &req("openconnect.save", &[("name", "work"), ("server", "vpn.example.com"), (key, value)])).await;
            assert!(result.is_err(), "{label}: expected error");
        }
        assert!(list(&app).is_empty(), "rejected saves must not create profiles");
        assert!(action(&app, &req("openconnect.up", &[("name", "missing")])).await.is_err(), "starting an unknown profile must fail");
    }

    #[tokio::test]
    async fn clock_validation() {
        let (app, _) = test_env();
        for bad in ["", "abc", "1", "99999999999"] {
            assert!(action(&app, &req("openconnect.setclock", &[("epoch", bad)])).await.is_err(), "accepted {bad:?}");
        }
        let steps = action(&app, &req("openconnect.setclock", &[("epoch", "1800000000")])).await.unwrap();
        assert!(steps.len() == 1 && steps[0].args[2] == "@1800000000");
    }

    #[test]
    fn transport_detection() {
        let logs: Vec<String> = [
            "Configured as 10.0.0.2, with SSL connected and DTLS connected",
            "Connected as 10.0.0.2, using SSL, with DTLS in progress",
            "Established DTLS connection (using GnuTLS). Ciphersuite (DTLS1.2)-(RSA)-(CHACHA20-POLY1305).",
        ]
        .map(String::from)
        .to_vec();
        assert!(transport(&logs[1..2]) == "TLS" && transport(&logs[..1]) == "DTLS" && transport(&logs[1..]) == "DTLS" && transport(&[]).is_empty());
    }

    #[test]
    fn transport_with_compression() {
        let logs: Vec<String> = [
            "Established DTLS connection (using GnuTLS). Ciphersuite (DTLS1.2)-(PSK)-(AES-256-GCM).",
            "Configured as 10.10.10.81, with SSL + LZ4 connected and DTLS + LZ4 connected",
        ]
        .map(String::from)
        .to_vec();
        assert_eq!(transport(&logs), "DTLS");
        assert_eq!(transport(&["Configured as 10.0.0.2, with SSL + LZ4 connected and DTLS + LZ4 in progress".to_string()]), "TLS");
    }

    #[test]
    fn shipped_files() {
        assert!(UNIT_TEMPLATE.contains("--non-inter") && UNIT_TEMPLATE.contains("StandardInput=file:"), "unit template incomplete");
        assert!(!UNIT_TEMPLATE.contains("Conflicts="), "unit must not use Conflicts; mutual exclusion is checked explicitly");
        if crate::util::available("sh") {
            use std::io::Write;
            let mut child = std::process::Command::new("sh").arg("-n").stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().unwrap();
            child.stdin.take().unwrap().write_all(WRAPPER_SCRIPT.as_bytes()).unwrap();
            let out = child.wait_with_output().unwrap();
            assert!(out.status.success(), "wrapper has a syntax error: {}", String::from_utf8_lossy(&out.stderr));
        }
    }

    #[tokio::test]
    async fn data_shape_matches_go_key_order() {
        let (app, _) = test_env();
        let resp = data(&app, Rq::test("GET", "/api/openconnect", b"")).await;
        let body = http_body_util::BodyExt::collect(resp.into_body()).await.unwrap().to_bytes();
        let text = String::from_utf8(body.to_vec()).unwrap();
        let keys = ["\"clock\"", "\"installHint\"", "\"installed\"", "\"lanFound\"", "\"logs\"", "\"profiles\"", "\"status\"", "\"v2rayaActive\""];
        let positions: Vec<usize> = keys.iter().map(|k| text.find(k).unwrap_or_else(|| panic!("{k} missing in {text}"))).collect();
        assert!(positions.windows(2).all(|w| w[0] < w[1]), "key order differs from Go: {text}");
        assert!(text.contains("\"profiles\":[]") && text.contains("\"logs\":null"), "{text}");
        assert!(text.find("\"deviceTime\"").unwrap() < text.find("\"ntpSynced\"").unwrap());
    }

    /// Device level test, opt in with `OC_E2E=save,up,status,down ...` as root on the stick
    /// (phases: save, up, status, down, enable, disable, delete). Parameters come from
    /// OC_E2E_SERVER, OC_E2E_PIN, OC_E2E_SNI, OC_E2E_USER, OC_E2E_PASSWORD, OC_E2E_SELF,
    /// OC_E2E_EXTRA, OC_E2E_NAME and OC_E2E_STATE.
    #[tokio::test]
    async fn device() {
        let Ok(phases) = std::env::var("OC_E2E") else {
            eprintln!("OC_E2E not set");
            return;
        };
        let env = |k: &str| std::env::var(k).unwrap_or_default();
        let state = if env("OC_E2E_STATE").is_empty() { "/var/lib/openstick-webui".to_string() } else { env("OC_E2E_STATE") };
        let app = App::new(&state);
        let name = if env("OC_E2E_NAME").is_empty() { "e2e".to_string() } else { env("OC_E2E_NAME") };
        let do_action = |action_name: String, extra: Vec<(String, String)>| {
            let app = app.clone();
            let name = name.clone();
            async move {
                let mut params = vec![("name".to_string(), name)];
                params.extend(extra);
                let borrowed: Vec<(&str, &str)> = params.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
                let plan = action(&app, &req(&action_name, &borrowed)).await;
                println!("== {action_name}: plan={:?}", plan.as_ref().map(|s| s.len()));
                let Ok(steps) = plan else { return };
                for step in steps {
                    println!("-> {}", step.name);
                    if let Some(run) = step.run {
                        let ctx = crate::exec::JobCtx { cancel: Cancel::new(), out: crate::exec::Out::new(1 << 20) };
                        let result = run(ctx.clone()).await;
                        print!("{}", ctx.out.text());
                        if let Err(e) = result {
                            println!("step error: {e}");
                            return;
                        }
                        continue;
                    }
                    let args: Vec<&str> = step.args.iter().map(String::as_str).collect();
                    let (out, res) = command(&Cancel::new(), None, &step.input, &step.name, &args).await;
                    print!("{out}");
                    if let Err(e) = res {
                        println!("step error: {e}");
                        return;
                    }
                }
            }
        };
        for phase in phases.split(',') {
            match phase {
                "save" => {
                    let extra = [("server", "OC_E2E_SERVER"), ("serverCerts", "OC_E2E_PIN"), ("sni", "OC_E2E_SNI"), ("username", "OC_E2E_USER"), ("password", "OC_E2E_PASSWORD"), ("routeSelf", "OC_E2E_SELF"), ("extra", "OC_E2E_EXTRA")]
                        .iter()
                        .map(|(k, e)| (k.to_string(), env(e)))
                        .chain([("userAgent".to_string(), "OpenStickTest/1.0 (linux)".to_string())])
                        .collect();
                    do_action("openconnect.save".into(), extra).await;
                }
                "status" => {
                    let resp = data(&app, Rq::test("GET", &format!("/api/openconnect?profile={name}"), b"")).await;
                    let body = http_body_util::BodyExt::collect(resp.into_body()).await.unwrap().to_bytes();
                    let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
                    println!("{}", serde_json::to_string_pretty(&value).unwrap());
                }
                other => do_action(format!("openconnect.{other}"), vec![]).await,
            }
        }
    }
}
