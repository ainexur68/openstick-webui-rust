//! Small helpers shared by every module: time formatting, lexical path
//! cleaning (Go `filepath` semantics), validators, atomic writes and tokens.

use base64::Engine;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

// ---------------------------------------------------------------------------
// Time
// ---------------------------------------------------------------------------

/// A wall clock instant with Go `time.Time` JSON compatibility (RFC 3339 with
/// nanoseconds and the local offset).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Time {
    pub secs: i64,
    pub nanos: u32,
}

impl Time {
    pub fn now() -> Time {
        let d = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        Time { secs: d.as_secs() as i64, nanos: d.subsec_nanos() }
    }
    pub fn add_secs(self, s: i64) -> Time {
        Time { secs: self.secs + s, nanos: self.nanos }
    }
    pub fn from_system(t: SystemTime) -> Time {
        match t.duration_since(UNIX_EPOCH) {
            Ok(d) => Time { secs: d.as_secs() as i64, nanos: d.subsec_nanos() },
            Err(e) => {
                let d = e.duration();
                let mut secs = -(d.as_secs() as i64);
                let mut nanos = d.subsec_nanos();
                if nanos > 0 {
                    secs -= 1;
                    nanos = 1_000_000_000 - nanos;
                }
                Time { secs, nanos }
            }
        }
    }
    pub fn is_before(self, other: Time) -> bool {
        self < other
    }
    /// RFC 3339 with nanoseconds trimmed of trailing zeros, local offset.
    pub fn rfc3339_nano(self) -> String {
        format_time(self, true, true)
    }
    /// RFC 3339 without fractional seconds, local offset (Go `time.RFC3339`).
    pub fn rfc3339(self) -> String {
        format_time(self, false, true)
    }
    pub fn utc_rfc3339_nano(self) -> String {
        format_time(self, true, false)
    }
}

impl Serialize for Time {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.rfc3339_nano())
    }
}
impl<'de> Deserialize<'de> for Time {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        parse_rfc3339(&text).ok_or_else(|| serde::de::Error::custom("invalid time"))
    }
}

// libc::time_t is flagged on musl only because 32-bit targets will change; it is i64 on aarch64.
#[allow(deprecated)]
fn local_offset(secs: i64) -> i64 {
    // SAFETY: localtime_r only writes into the zeroed tm we provide.
    unsafe {
        let t: libc::time_t = secs as libc::time_t;
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&t, &mut tm).is_null() {
            return 0;
        }
        tm.tm_gmtoff as i64
    }
}

pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

pub fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Broken down local (or UTC) time: (year, month, day, hour, minute, second, offset seconds).
pub fn broken_down(secs: i64, local: bool) -> (i64, i64, i64, i64, i64, i64, i64) {
    let off = if local { local_offset(secs) } else { 0 };
    let t = secs + off;
    let days = t.div_euclid(86400);
    let rem = t.rem_euclid(86400);
    let (y, m, d) = civil_from_days(days);
    (y, m, d, rem / 3600, rem % 3600 / 60, rem % 60, off)
}

fn format_time(t: Time, nanos: bool, local: bool) -> String {
    let (y, mo, d, h, mi, s, off) = broken_down(t.secs, local);
    let mut out = format!("{y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}");
    if nanos && t.nanos != 0 {
        let frac = format!("{:09}", t.nanos);
        out.push('.');
        out.push_str(frac.trim_end_matches('0'));
    }
    if off == 0 {
        out.push('Z');
    } else {
        let sign = if off < 0 { '-' } else { '+' };
        let a = off.abs();
        out.push_str(&format!("{sign}{:02}:{:02}", a / 3600, a % 3600 / 60));
    }
    out
}

pub fn parse_rfc3339(text: &str) -> Option<Time> {
    let b = text.as_bytes();
    if b.len() < 20 {
        return None;
    }
    let num = |a: usize, z: usize| -> Option<i64> { text.get(a..z)?.parse::<i64>().ok() };
    if b[4] != b'-' || b[7] != b'-' || (b[10] != b'T' && b[10] != b't') || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let (y, mo, d, h, mi, s) = (num(0, 4)?, num(5, 7)?, num(8, 10)?, num(11, 13)?, num(14, 16)?, num(17, 19)?);
    let mut i = 19;
    let mut nanos: u32 = 0;
    if b[i] == b'.' {
        let start = i + 1;
        i = start;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == start {
            return None;
        }
        let mut frac = text[start..i].to_string();
        frac.truncate(9);
        while frac.len() < 9 {
            frac.push('0');
        }
        nanos = frac.parse().ok()?;
    }
    let off = match b.get(i)? {
        b'Z' | b'z' if i + 1 == b.len() => 0,
        b'+' | b'-' if i + 6 == b.len() && b[i + 3] == b':' => {
            let hh = num(i + 1, i + 3)?;
            let mm = num(i + 4, i + 6)?;
            let v = hh * 3600 + mm * 60;
            if b[i] == b'-' {
                -v
            } else {
                v
            }
        }
        _ => return None,
    };
    let days = days_from_civil(y, mo, d);
    Some(Time { secs: days * 86400 + h * 3600 + mi * 60 + s - off, nanos })
}

// ---------------------------------------------------------------------------
// Paths (Go filepath semantics, lexical only)
// ---------------------------------------------------------------------------

/// `filepath.Clean`.
pub fn clean_path(path: &str) -> String {
    if path.is_empty() {
        return ".".into();
    }
    let rooted = path.starts_with('/');
    let mut out: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if let Some(last) = out.last() {
                    if *last != ".." {
                        out.pop();
                        continue;
                    }
                }
                if !rooted {
                    out.push("..");
                }
            }
            p => out.push(p),
        }
    }
    let joined = out.join("/");
    if rooted {
        format!("/{joined}")
    } else if joined.is_empty() {
        ".".into()
    } else {
        joined
    }
}

/// `filepath.Dir`.
pub fn dir_of(path: &str) -> String {
    match path.rfind('/') {
        None => ".".into(),
        Some(i) => clean_path(&path[..=i]),
    }
}

/// `filepath.Base`.
pub fn base_of(path: &str) -> String {
    if path.is_empty() {
        return ".".into();
    }
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() {
        return "/".into();
    }
    match trimmed.rfind('/') {
        Some(i) => trimmed[i + 1..].to_string(),
        None => trimmed.to_string(),
    }
}

/// `filepath.Join` for two or more elements.
pub fn join_path(parts: &[&str]) -> String {
    let joined: Vec<&str> = parts.iter().copied().filter(|p| !p.is_empty()).collect();
    if joined.is_empty() {
        return String::new();
    }
    clean_path(&joined.join("/"))
}

/// `filepath.Glob` for patterns whose wildcard `*` appears in any component.
pub fn glob(pattern: &str) -> Vec<String> {
    let rooted = pattern.starts_with('/');
    let comps: Vec<&str> = pattern.split('/').filter(|c| !c.is_empty()).collect();
    let mut current = vec![if rooted { "/".to_string() } else { String::new() }];
    for comp in comps {
        let mut next = Vec::new();
        for base in &current {
            if comp.contains('*') {
                let dir = if base.is_empty() { ".".to_string() } else { base.clone() };
                if let Ok(rd) = fs::read_dir(&dir) {
                    let mut names: Vec<String> = rd.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
                    names.sort();
                    for n in names {
                        if wildcard(comp, &n) {
                            next.push(join_base(base, &n));
                        }
                    }
                }
            } else {
                let p = join_base(base, comp);
                if fs::symlink_metadata(&p).is_ok() {
                    next.push(p);
                }
            }
        }
        current = next;
    }
    if current.len() == 1 && (current[0].is_empty() || current[0] == "/") {
        return vec![];
    }
    current
}

fn join_base(base: &str, name: &str) -> String {
    if base.is_empty() {
        name.to_string()
    } else if base.ends_with('/') {
        format!("{base}{name}")
    } else {
        format!("{base}/{name}")
    }
}

fn wildcard(pattern: &str, name: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let n: Vec<char> = name.chars().collect();
    fn go(p: &[char], n: &[char]) -> bool {
        match p.first() {
            None => n.is_empty(),
            Some('*') => (0..=n.len()).any(|i| go(&p[1..], &n[i..])),
            Some(c) => n.first() == Some(c) && go(&p[1..], &n[1..]),
        }
    }
    go(&p, &n)
}

// ---------------------------------------------------------------------------
// Files
// ---------------------------------------------------------------------------

/// Go style "op path: reason" for an I/O error.
pub fn path_err(op: &str, path: &str, e: &io::Error) -> String {
    format!("{op} {path}: {}", os_msg(e))
}

/// Lower-cased errno text matching Go's `syscall.Errno` strings.
pub fn os_msg(e: &io::Error) -> String {
    if let Some(code) = e.raw_os_error() {
        let mut buf = [0 as libc::c_char; 256];
        // SAFETY: buf is valid for 256 bytes and strerror_r NUL terminates it.
        unsafe {
            if libc::strerror_r(code, buf.as_mut_ptr(), buf.len()) == 0 {
                let s = std::ffi::CStr::from_ptr(buf.as_ptr()).to_string_lossy().into_owned();
                let mut chars = s.chars();
                if let Some(f) = chars.next() {
                    return f.to_lowercase().collect::<String>() + chars.as_str();
                }
            }
        }
    }
    e.to_string()
}

/// `readText`: file contents, NUL removed, trimmed; empty on any error.
pub fn read_text<P: AsRef<Path>>(path: P) -> String {
    match fs::read(path) {
        Ok(b) => String::from_utf8_lossy(&b).replace('\0', "").trim().to_string(),
        Err(_) => String::new(),
    }
}

pub fn number(s: &str) -> f64 {
    s.trim().parse::<f64>().unwrap_or(0.0)
}

pub fn clean_lines(s: &str) -> Vec<String> {
    s.split('\n').filter(|l| !l.trim().is_empty()).map(|l| l.trim().to_string()).collect()
}

/// Write via a temp file in the same directory, fsync, then rename.
pub fn atomic_write<P: AsRef<Path>>(path: P, data: &[u8], mode: u32) -> io::Result<()> {
    let path = path.as_ref();
    let dir = match path.parent() {
        Some(d) if !d.as_os_str().is_empty() => d.to_path_buf(),
        _ => Path::new(".").to_path_buf(),
    };
    let mut rnd = [0u8; 6];
    fill_random(&mut rnd);
    let name = dir.join(format!(".openstick-{}", rnd.iter().map(|b| format!("{b:02x}")).collect::<String>()));
    let result = (|| {
        let mut f = fs::OpenOptions::new().write(true).create_new(true).mode_compat(0o600).open(&name)?;
        f.set_permissions(fs::Permissions::from_mode(mode))?;
        f.write_all(data)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&name, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&name);
    }
    result
}

trait OpenModeCompat {
    fn mode_compat(&mut self, mode: u32) -> &mut Self;
}
impl OpenModeCompat for fs::OpenOptions {
    fn mode_compat(&mut self, mode: u32) -> &mut Self {
        std::os::unix::fs::OpenOptionsExt::mode(self, mode)
    }
}

// ---------------------------------------------------------------------------
// Randomness and tokens
// ---------------------------------------------------------------------------

pub fn fill_random(buf: &mut [u8]) {
    use ring::rand::SecureRandom;
    ring::rand::SystemRandom::new().fill(buf).expect("system randomness unavailable");
}

pub fn b64url(data: &[u8]) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(data)
}

pub fn random_token(n: usize) -> String {
    let mut b = vec![0u8; n];
    fill_random(&mut b);
    b64url(&b)
}

/// Session table key: URL-safe base64 of the SHA-256 of the cookie token.
pub fn session_key(token: &str) -> String {
    let d = ring::digest::digest(&ring::digest::SHA256, token.as_bytes());
    b64url(d.as_ref())
}

pub fn hex_upper(data: &[u8]) -> String {
    data.iter().map(|b| format!("{b:02X}")).collect()
}

// ---------------------------------------------------------------------------
// Validators and small helpers
// ---------------------------------------------------------------------------

pub fn choice(value: &str, allowed: &[&str]) -> bool {
    allowed.contains(&value)
}

pub fn require(value: &str, label: &str) -> Result<(), String> {
    if value.trim().is_empty() {
        Err(format!("{label} is required"))
    } else {
        Ok(())
    }
}

/// Matches `^[first][rest]{min-1,max-1}$` style patterns on ASCII.
pub fn shape(s: &str, min: usize, max: usize, first: fn(u8) -> bool, rest: fn(u8) -> bool) -> bool {
    let b = s.as_bytes();
    if b.len() < min || b.len() > max || b.is_empty() {
        return false;
    }
    first(b[0]) && b[1..].iter().all(|c| rest(*c))
}

pub fn all_bytes(s: &str, min: usize, max: usize, class: fn(u8) -> bool) -> bool {
    let b = s.as_bytes();
    b.len() >= min && b.len() <= max && b.iter().all(|c| class(*c))
}

pub fn is_digit(c: u8) -> bool {
    c.is_ascii_digit()
}
pub fn is_alnum(c: u8) -> bool {
    c.is_ascii_alphanumeric()
}

/// Minimal `net/url.Values` decoding of a query string.
pub fn parse_query(raw: &str) -> Vec<(String, String)> {
    raw.split('&')
        .filter(|p| !p.is_empty())
        .map(|pair| {
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            (percent_decode(k, true), percent_decode(v, true))
        })
        .collect()
}

pub fn percent_decode(s: &str, plus: bool) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() && hexv(b[i + 1]).is_some() && hexv(b[i + 2]).is_some() => {
                out.push(hexv(b[i + 1]).unwrap() * 16 + hexv(b[i + 2]).unwrap());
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
    String::from_utf8_lossy(&out).into_owned()
}

fn hexv(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

/// Go `os.FileMode.String()` for a std `Metadata` (flag letters then rwx bits).
pub fn mode_string(meta: &fs::Metadata) -> String {
    use std::os::unix::fs::FileTypeExt;
    let ft = meta.file_type();
    let mode = meta.permissions().mode();
    let mut s = String::new();
    if ft.is_dir() {
        s.push('d');
    }
    if ft.is_symlink() {
        s.push('L');
    }
    if ft.is_block_device() || ft.is_char_device() {
        s.push('D');
    }
    if ft.is_fifo() {
        s.push('p');
    }
    if ft.is_socket() {
        s.push('S');
    }
    if mode & 0o4000 != 0 {
        s.push('u');
    }
    if mode & 0o2000 != 0 {
        s.push('g');
    }
    if ft.is_char_device() {
        s.push('c');
    }
    if mode & 0o1000 != 0 {
        s.push('t');
    }
    if s.is_empty() {
        s.push('-');
    }
    for (i, c) in "rwxrwxrwx".chars().enumerate() {
        s.push(if mode & (1 << (8 - i)) != 0 { c } else { '-' });
    }
    s
}

pub fn log_line(msg: &str) {
    let (y, mo, d, h, mi, s, _) = broken_down(Time::now().secs, true);
    eprintln!("{y:04}/{mo:02}/{d:02} {h:02}:{mi:02}:{s:02} {msg}");
}

#[macro_export]
macro_rules! logf {
    ($($arg:tt)*) => { $crate::util::log_line(&format!($($arg)*)) };
}

/// Executable lookup in the process PATH (`exec.LookPath`).
pub fn available(name: &str) -> bool {
    let path = std::env::var("PATH").unwrap_or_default();
    path.split(':').any(|dir| {
        let dir = if dir.is_empty() { "." } else { dir };
        match fs::metadata(format!("{dir}/{name}")) {
            Ok(m) => m.is_file() && m.permissions().mode() & 0o111 != 0,
            Err(_) => false,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_round_trip_with_go_format() {
        let t = parse_rfc3339("2026-12-13T15:31:08.123456789+05:30").unwrap();
        assert_eq!(t.nanos, 123456789);
        assert_eq!(t.utc_rfc3339_nano(), "2026-12-13T10:01:08.123456789Z");
        let z = parse_rfc3339("0001-01-01T00:00:00Z").unwrap();
        assert!(z.secs < 0);
        assert_eq!(parse_rfc3339("2024-01-01T00:00:00Z").unwrap().secs, 1704067200);
    }

    #[test]
    fn go_path_semantics() {
        assert_eq!(clean_path("/a/../b//c/."), "/b/c");
        assert_eq!(clean_path(""), ".");
        assert_eq!(clean_path("etc/NetworkManager/system-connections/../../shadow"), "etc/shadow");
        assert_eq!(dir_of("/a/b"), "/a");
        assert_eq!(dir_of("/a"), "/");
        assert_eq!(base_of("/a/b.conf"), "b.conf");
    }
}
