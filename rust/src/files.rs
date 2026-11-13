//! Administrator file manager endpoints (files.go).
//!
//! Protects the console's own state directory, credential files and
//! pseudo-filesystems from accidental writes.

use crate::app::App;
use crate::http::{fail, full, respond, set_header, ChanBody, Resp, Rq};
use crate::util::{atomic_write, base_of, clean_path, dir_of, join_path, mode_string, path_err, Time};
use hyper::{Response, StatusCode};
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;

pub fn safe_path(path: &str) -> Result<String, String> {
    if !path.starts_with('/') || path.contains('\0') {
        return Err("an absolute path is required".into());
    }
    let path = clean_path(path);
    if path == "/" || protected_path(&path) {
        return Err("protected path: use the terminal if you really need to change it".into());
    }
    Ok(path)
}

pub fn protected_path(path: &str) -> bool {
    protected_depth(path, 0)
}

fn protected_depth(path: &str, depth: u32) -> bool {
    if depth > 40 {
        return true; // Refuse symlink loops instead of guessing at the target.
    }
    for prefix in ["/dev", "/proc", "/sys", "/var/lib/openstick-webui", "/etc/shadow", "/etc/gshadow"] {
        if path == prefix || path.starts_with(&format!("{prefix}/")) {
            return true;
        }
    }
    // Resolve each symlink lexically, even if its final destination does not yet
    // exist. canonicalize alone cannot protect a dangling link to a credential.
    let mut current = path.to_string();
    while current != "/" && current != "." && !current.is_empty() {
        if let Ok(md) = std::fs::symlink_metadata(&current) {
            if md.file_type().is_symlink() {
                let Ok(target) = std::fs::read_link(&current) else { return true };
                let mut target = target.to_string_lossy().into_owned();
                if !target.starts_with('/') {
                    target = join_path(&[&dir_of(&current), &target]);
                }
                let suffix = path.strip_prefix(&current).unwrap_or("").trim_start_matches('/');
                return protected_depth(&join_path(&[&target, suffix]), depth + 1);
            }
        }
        current = dir_of(&current);
    }
    false
}

pub async fn files(_app: &Arc<App>, rq: Rq) -> Resp {
    let mut path = clean_path(&rq.query("path"));
    if !path.starts_with('/') {
        path = "/etc".into();
    }
    if protected_path(&path) {
        return fail(403, "Protected directory");
    }
    let rd = match std::fs::read_dir(&path) {
        Ok(r) => r,
        Err(e) => return fail(400, &path_err("open", &path, &e)),
    };
    let mut files: Vec<(bool, String, Value)> = Vec::new();
    for entry in rd.flatten() {
        let Ok(md) = std::fs::symlink_metadata(entry.path()) else { continue };
        let name = entry.file_name().to_string_lossy().into_owned();
        let directory = md.is_dir();
        let modified = md.modified().map(Time::from_system).unwrap_or_default();
        files.push((
            directory,
            name.clone(),
            json!({"name": name, "directory": directory, "size": md.len(), "mode": mode_string(&md), "modified": modified, "symlink": md.file_type().is_symlink()}),
        ));
    }
    files.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let list: Vec<Value> = files.into_iter().map(|f| f.2).collect();
    respond(&json!({"path": path, "files": list}))
}

pub async fn file_get(_app: &Arc<App>, rq: Rq) -> Resp {
    let path = match safe_path(&rq.query("path")) {
        Ok(p) => p,
        Err(e) => return fail(400, &e),
    };
    let md = match std::fs::metadata(&path) {
        Ok(m) => m,
        Err(e) => return fail(400, &path_err("stat", &path, &e)),
    };
    if !md.is_file() || md.len() > 1 << 20 {
        return fail(400, "Editor supports regular text files up to 1 MiB");
    }
    let data = match std::fs::read(&path) {
        Ok(d) => d,
        Err(e) => return fail(400, &path_err("open", &path, &e)),
    };
    if data.contains(&0) {
        return fail(400, "Binary file: download instead");
    }
    respond(&json!({"path": path, "content": String::from_utf8_lossy(&data), "mode": md.permissions().mode() & 0o777}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveRequest {
    #[serde(default, alias = "Path")]
    path: String,
    #[serde(default, alias = "Content")]
    content: String,
    #[serde(default, alias = "Confirm")]
    confirm: bool,
}

pub async fn file_save(app: &Arc<App>, mut rq: Rq) -> Resp {
    let request: SaveRequest = match rq.decode(crate::http::MAX_API_BODY).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    if !request.confirm {
        return fail(400, "Confirmation required");
    }
    let path = match safe_path(&request.path) {
        Ok(p) => p,
        Err(e) => return fail(400, &e),
    };
    if request.content.len() > 1 << 20 {
        return fail(400, "Text file exceeds 1 MiB");
    }
    let mut mode = 0o644;
    if let Ok(md) = std::fs::symlink_metadata(&path) {
        if !md.is_file() {
            return fail(400, "Only regular files can be replaced (not symlinks)");
        }
        mode = md.permissions().mode() & 0o777;
        let old = match std::fs::read(&path) {
            Ok(o) => o,
            Err(e) => return fail(500, &path_err("open", &path, &e)),
        };
        if let Err(e) = atomic_write(format!("{path}.webui.bak"), &old, 0o600) {
            return fail(500, &e.to_string());
        }
    }
    if let Err(e) = atomic_write(&path, request.content.as_bytes(), mode) {
        return fail(500, &e.to_string());
    }
    app.audit("file.save", &path, true);
    respond(&json!({"ok": true}))
}

/// Streams a regular file with `Content-Length`, `Last-Modified` and single range support.
pub fn serve_file(path: &str, range_header: &str, disposition: Option<String>) -> Resp {
    let mut file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) => return fail(400, &path_err("open", path, &e)),
    };
    let md = match file.metadata() {
        Ok(m) => m,
        Err(e) => return fail(400, &e.to_string()),
    };
    let size = md.len();
    let (mut start, mut end, mut status) = (0u64, size, StatusCode::OK);
    if let Some(spec) = range_header.strip_prefix("bytes=") {
        if !spec.contains(',') {
            let (a, b) = spec.split_once('-').unwrap_or(("", ""));
            let parsed = if a.is_empty() {
                b.parse::<u64>().ok().filter(|n| *n > 0).map(|n| (size.saturating_sub(n), size))
            } else {
                a.parse::<u64>().ok().map(|s| (s, if b.is_empty() { size } else { b.parse::<u64>().map(|e| e + 1).unwrap_or(size).min(size) }))
            };
            match parsed {
                Some((s, e)) if s < size && s < e => {
                    start = s;
                    end = e;
                    status = StatusCode::PARTIAL_CONTENT;
                }
                _ => {
                    let mut r = Response::new(full(""));
                    *r.status_mut() = StatusCode::RANGE_NOT_SATISFIABLE;
                    set_header(&mut r, "content-range", &format!("bytes */{size}"));
                    return r;
                }
            }
        }
    }
    let (tx, body) = ChanBody::channel();
    let mut remaining = end - start;
    if start > 0 {
        use std::io::Seek;
        let _ = file.seek(std::io::SeekFrom::Start(start));
    }
    tokio::spawn(async move {
        let mut buf = vec![0u8; 32 << 10];
        while remaining > 0 {
            let want = buf.len().min(remaining as usize);
            match file.read(&mut buf[..want]) {
                Ok(0) => break,
                Ok(n) => {
                    remaining -= n as u64;
                    if tx.send(Ok(bytes::Bytes::copy_from_slice(&buf[..n]))).await.is_err() {
                        break;
                    }
                }
                Err(e) => {
                    let _ = tx.send(Err(e)).await;
                    break;
                }
            }
        }
    });
    let mut resp = Response::new(body);
    *resp.status_mut() = status;
    set_header(&mut resp, "content-length", &(end - start).to_string());
    set_header(&mut resp, "accept-ranges", "bytes");
    if status == StatusCode::PARTIAL_CONTENT {
        set_header(&mut resp, "content-range", &format!("bytes {}-{}/{size}", start, end - 1));
    }
    if let Some(d) = disposition {
        set_header(&mut resp, "content-disposition", &d);
    }
    if let Ok(m) = md.modified() {
        set_header(&mut resp, "last-modified", &http_date(Time::from_system(m).secs));
    }
    resp
}

fn http_date(secs: i64) -> String {
    let (y, mo, d, h, mi, s, _) = crate::util::broken_down(secs, false);
    let days = crate::util::days_from_civil(y, mo, d);
    let wd = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"][days.rem_euclid(7) as usize];
    let month = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][(mo - 1) as usize];
    format!("{wd}, {d:02} {month} {y:04} {h:02}:{mi:02}:{s:02} GMT")
}

pub async fn file_download(_app: &Arc<App>, rq: Rq) -> Resp {
    let path = match safe_path(&rq.query("path")) {
        Ok(p) => p,
        Err(e) => return fail(400, &e),
    };
    match std::fs::metadata(&path) {
        Ok(m) if m.is_file() => {}
        _ => return fail(400, "Not a regular file"),
    }
    let disposition = format!("attachment; filename=\"{}\"", base_of(&path).replace('"', ""));
    let mut resp = serve_file(&path, rq.header("range"), Some(disposition));
    set_header(&mut resp, "content-type", "application/octet-stream");
    resp
}

pub async fn file_upload(app: &Arc<App>, mut rq: Rq) -> Resp {
    let path = match safe_path(&rq.query("path")) {
        Ok(p) => p,
        Err(e) => return fail(400, &e),
    };
    if std::fs::symlink_metadata(&path).is_ok() {
        return fail(400, "Choose a new filename; uploads never overwrite existing files");
    }
    let data = match rq.body_bytes(crate::http::MAX_API_BODY).await {
        Ok(d) => d,
        Err(_) => return fail(400, "Upload exceeds 16 MiB or could not be read"),
    };
    if let Err(e) = atomic_write(&path, &data, 0o600) {
        return fail(500, &e.to_string());
    }
    app.audit("file.upload", &path, true);
    respond(&json!({"ok": true}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_path_protections() {
        for p in ["/", "relative", "/proc/sys/kernel/hostname", "/dev/mmcblk0", "/sys/class/net", "/etc/shadow", "/var/lib/openstick-webui/auth.json"] {
            assert!(safe_path(p).is_err(), "accepted protected path {p}");
        }
        let dir = tempfile::tempdir().unwrap();
        let link = dir.path().join("shadow");
        std::os::unix::fs::symlink("/etc/shadow", &link).unwrap();
        assert!(safe_path(link.to_str().unwrap()).is_err(), "symlink bypass accepted");
        assert!(safe_path("/etc/hosts").is_ok());
    }
}
