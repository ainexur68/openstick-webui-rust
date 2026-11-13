//! Configuration backup, restore and calibration download (backup.go).
//!
//! Archives are interchangeable with the Go build: gzip compressed tar with a
//! `manifest.json` first and regular files named without a leading slash.
//! Console credentials, system passwords, firmware and executables are excluded;
//! network and WireGuard secrets ARE included.

use crate::app::{App, VERSION};
use crate::http::{fail, full, respond, set_header, ChanBody, Resp, Rq};
use crate::util::{atomic_write, choice, clean_path, dir_of, path_err, read_text, Time};
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use hyper::Response;
use serde_json::json;
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;

/// Extension point: phase 2 modules append their state files here.
pub const BACKUP_ROOTS: &[&str] = &[
    "etc/NetworkManager/system-connections", "etc/wireguard", "etc/hostapd",
    "etc/dnsmasq.d", "etc/ssh/sshd_config.d", "etc/cron.d",
    "etc/sysctl.d/90-openstick-webui.conf", "etc/hostname", "etc/hosts",
    "etc/nftables.conf", "var/lib/openstick-webui/firewall.nft",
    "var/lib/openstick-webui/ttl.json", "var/lib/openstick-webui/ttl.nft",
    "var/lib/openstick-webui/root.crontab",
    // OpenConnect profiles, uploaded certificates and stored passwords.
    "etc/openstick/openconnect", "var/lib/openstick-webui/openconnect",
    "var/lib/openstick-webui/v2raya/nodes.json", "var/lib/openstick-webui/v2raya/settings.json",
];

pub fn allowed_backup_path(name: &str) -> bool {
    if name.starts_with('/') || clean_path(name) != name {
        return false;
    }
    BACKUP_ROOTS.iter().any(|root| name == *root || name.starts_with(&format!("{root}/")))
}

fn walk(path: &str, out: &mut Vec<(String, std::fs::Metadata)>) {
    let Ok(md) = std::fs::symlink_metadata(path) else { return };
    if md.is_dir() {
        let Ok(rd) = std::fs::read_dir(path) else { return };
        let mut names: Vec<String> = rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        for n in names {
            walk(&format!("{}/{n}", path.trim_end_matches('/')), out);
        }
    } else if md.is_file() && md.len() <= 2 << 20 {
        out.push((path.to_string(), md));
    }
}

pub fn build_archive() -> std::io::Result<Vec<u8>> {
    let gz = GzEncoder::new(Vec::new(), Compression::default());
    let mut archive = tar::Builder::new(gz);
    let manifest = serde_json::to_vec(&json!({"version": VERSION, "created": Time::now(), "hostname": read_text("/etc/hostname")}))?;
    let mut header = tar::Header::new_ustar();
    header.set_mode(0o600);
    header.set_size(manifest.len() as u64);
    header.set_mtime(0);
    archive.append_data(&mut header, "manifest.json", &manifest[..])?;
    for root in BACKUP_ROOTS {
        let mut files = Vec::new();
        walk(&format!("/{root}"), &mut files);
        for (path, md) in files {
            let Ok(data) = std::fs::read(&path) else { continue };
            let mut header = tar::Header::new_ustar();
            header.set_mode(md.permissions().mode() & 0o777);
            header.set_size(data.len() as u64);
            header.set_mtime(md.modified().map(|t| Time::from_system(t).secs.max(0) as u64).unwrap_or(0));
            let _ = archive.append_data(&mut header, path.trim_start_matches('/'), &data[..]);
        }
    }
    archive.into_inner()?.finish()
}

pub async fn backup(app: &Arc<App>, _rq: Rq) -> Resp {
    let data = match build_archive() {
        Ok(d) => d,
        Err(e) => return fail(500, &e.to_string()),
    };
    let (y, mo, d, h, mi, s, _) = crate::util::broken_down(Time::now().secs, true);
    let mut resp = Response::new(full(data));
    set_header(&mut resp, "content-type", "application/gzip");
    set_header(&mut resp, "content-disposition", &format!("attachment; filename=\"openstick-config-{y:04}{mo:02}{d:02}-{h:02}{mi:02}{s:02}.tar.gz\""));
    app.audit("backup.download", "configuration archive (contains network secrets)", true);
    resp
}

struct Entry {
    path: String,
    data: Vec<u8>,
    mode: u32,
}

/// Validates the whole archive before anything touches the live filesystem.
/// The error carries the HTTP status and message of the Go implementation.
fn parse_archive(body: &[u8]) -> Result<Vec<Entry>, (u16, String)> {
    let bad = |m: &str| (400u16, m.to_string());
    if body.len() < 10 || body[0] != 0x1f || body[1] != 0x8b {
        return Err(bad("Invalid gzip archive"));
    }
    let gz = GzDecoder::new(body);
    let mut archive = tar::Archive::new(gz.take(16 << 20));
    let mut entries: Vec<Entry> = Vec::new();
    let iter = archive.entries().map_err(|_| bad("Invalid or oversized archive"))?;
    for item in iter {
        let mut entry = item.map_err(|_| bad("Invalid or oversized archive"))?;
        let name = String::from_utf8_lossy(&entry.path_bytes()).into_owned();
        if name == "manifest.json" {
            continue;
        }
        let kind = entry.header().entry_type();
        let size = entry.header().size().unwrap_or(u64::MAX);
        let regular = kind == tar::EntryType::Regular || kind == tar::EntryType::Continuous;
        if !allowed_backup_path(&name) || !regular || size > 2 << 20 || entries.len() > 300 {
            return Err(bad(&format!("Unsafe or unsupported archive entry: {name}")));
        }
        let path = format!("/{name}");
        // Reject any existing symlink in the destination path.
        let mut parent = path.clone();
        while parent != "/" {
            if let Ok(md) = std::fs::symlink_metadata(&parent) {
                if md.file_type().is_symlink() {
                    return Err(bad("Symlink destination refused"));
                }
            }
            parent = dir_of(&parent);
        }
        let mode = entry.header().mode().unwrap_or(0o600) & 0o755;
        let mut data = Vec::new();
        entry.read_to_end(&mut data).map_err(|_| bad("Could not read archive entry"))?;
        entries.push(Entry { path, data, mode });
    }
    if entries.is_empty() {
        return Err(bad("Archive contains no supported configuration files"));
    }
    Ok(entries)
}

pub async fn restore(app: &Arc<App>, mut rq: Rq) -> Resp {
    if rq.query("confirm") != "yes" {
        return fail(400, "Restore confirmation required");
    }
    let body = rq.body_bytes(crate::http::MAX_API_BODY).await.unwrap_or_default();
    let entries = match parse_archive(&body) {
        Ok(e) => e,
        Err((status, message)) => return fail(status, &message),
    };
    for item in &entries {
        use std::os::unix::fs::DirBuilderExt;
        let dir = dir_of(&item.path);
        if let Err(e) = std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&dir) {
            return fail(500, &path_err("mkdir", &dir, &e));
        }
        if let Ok(previous) = std::fs::read(&item.path) {
            if let Err(e) = atomic_write(format!("{}.pre-restore", item.path), &previous, 0o600) {
                return fail(500, &e.to_string());
            }
        }
        if let Err(e) = atomic_write(&item.path, &item.data, item.mode | 0o600) {
            return fail(500, &e.to_string());
        }
    }
    app.audit("backup.restore", &format!("{} files; not activated", entries.len()), true);
    respond(&json!({"ok": true, "message": format!("Restored {} files. Reload connection profiles or reboot to activate. Previous files have .pre-restore backups.", entries.len())}))
}

pub async fn calibration(app: &Arc<App>, rq: Rq) -> Resp {
    let name = rq.query("partition");
    if !choice(&name, &["modemst1", "modemst2", "fsg", "fsc", "persist", "sec"]) {
        return fail(400, "Only calibration partitions may be downloaded");
    }
    let path = format!("/dev/disk/by-partlabel/{name}");
    let file = match std::fs::File::open(&path) {
        Ok(f) => f,
        Err(e) => return fail(400, &format!("Partition unavailable: {}", path_err("open", &path, &e))),
    };
    let (tx, body) = ChanBody::channel();
    let app = app.clone();
    let label = name.clone();
    tokio::spawn(async move {
        let mut reader = file.take(128 << 20);
        let mut buf = vec![0u8; 64 << 10];
        loop {
            match reader.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if tx.send(Ok(bytes::Bytes::copy_from_slice(&buf[..n]))).await.is_err() {
                        break;
                    }
                }
            }
        }
        app.audit("calibration.download", &label, true);
    });
    let mut resp = Response::new(body);
    set_header(&mut resp, "content-type", "application/octet-stream");
    set_header(&mut resp, "content-disposition", &format!("attachment; filename=\"{name}.bin\""));
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_allowlist() {
        for path in ["../etc/hosts", "/etc/hosts", "etc/../etc/shadow", "etc/NetworkManager/system-connections/../../shadow", "etc/shadow", "usr/local/bin/evil", "var/lib/openstick-webui/auth.json"] {
            assert!(!allowed_backup_path(path), "accepted {path:?}");
        }
        assert!(allowed_backup_path("etc/wireguard/wg0.conf"));
    }

    fn gz_tar(build: impl FnOnce(&mut tar::Builder<GzEncoder<Vec<u8>>>)) -> Vec<u8> {
        let mut b = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::default()));
        build(&mut b);
        b.into_inner().unwrap().finish().unwrap()
    }

    #[tokio::test]
    async fn restore_rejects_traversal_and_symlinks() {
        let app = crate::test_support::test_app();
        let traversal = gz_tar(|b| {
            let mut h = tar::Header::new_ustar();
            h.as_old_mut().name[..9].copy_from_slice(b"../escape");
            h.set_entry_type(tar::EntryType::Regular);
            h.set_mode(0o600);
            h.set_size(1);
            h.set_cksum();
            b.append(&h, &b"x"[..]).unwrap();
        });
        let symlink = gz_tar(|b| {
            let mut h = tar::Header::new_ustar();
            h.set_path("etc/hosts").unwrap();
            h.set_entry_type(tar::EntryType::Symlink);
            h.set_link_name("/etc/shadow").unwrap();
            h.set_mode(0o600);
            h.set_size(0);
            h.set_cksum();
            b.append(&h, &b""[..]).unwrap();
        });
        for archive in [traversal, symlink] {
            let rq = Rq::test("POST", "/api/restore?confirm=yes", &archive);
            let resp = restore(&app, rq).await;
            assert_eq!(resp.status().as_u16(), 400, "unsafe archive accepted");
        }
    }

    #[tokio::test]
    async fn restore_requires_confirmation_and_valid_gzip() {
        let app = crate::test_support::test_app();
        assert_eq!(restore(&app, Rq::test("POST", "/api/restore", b"x")).await.status().as_u16(), 400);
        assert_eq!(restore(&app, Rq::test("POST", "/api/restore?confirm=yes", b"not gzip")).await.status().as_u16(), 400);
    }

    /// Archive produced by the Go build (`archive/tar` writer, gzip) with a manifest and
    /// two allowed files; one is larger than a tar block to cover multi block data.
    #[test]
    fn parses_archive_written_by_the_go_build() {
        let data = include_bytes!("../tests/reference-backup.tar.gz");
        let entries = parse_archive(data).unwrap();
        let names: Vec<&str> = entries.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(names, vec!["/etc/hostname", "/etc/wireguard/wg0.conf"]);
        assert_eq!(entries[0].data, b"openstick\n");
        assert_eq!(entries[1].data.len(), 3000);
        assert_eq!(entries[1].mode, 0o600);
    }

    /// Helper for cross checking with the Go reader: OPENSTICK_DUMP_ARCHIVE=/path cargo test dump_archive.
    #[test]
    fn dump_archive_for_go_check() {
        if let Ok(path) = std::env::var("OPENSTICK_DUMP_ARCHIVE") {
            std::fs::write(path, build_archive().unwrap()).unwrap();
        }
    }

    #[test]
    fn archive_has_manifest_first() {
        let data = build_archive().unwrap();
        let mut a = tar::Archive::new(GzDecoder::new(&data[..]));
        let first = a.entries().unwrap().next().unwrap().unwrap();
        assert_eq!(first.path().unwrap().to_str().unwrap(), "manifest.json");
    }
}
