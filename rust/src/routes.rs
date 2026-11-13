//! Route table and the read-only API handlers (api.go).
//!
//! Extension point for later modules: add the method and path to `ROUTES`
//! and a matching arm to `call`. `/api/openconnect`, `/api/v2raya` and
//! `/api/v2raya/node` already dispatch to the stubs in `openconnect.rs` and
//! `v2raya/mod.rs`.

use crate::app::App;
use crate::exec::{json_output, output, run};
use crate::http::{fail, respond, serve_static, text_status, Resp, Rq};
use crate::monitor::{capabilities, network_data, split_nm};
use crate::util::{clean_lines, glob, read_text};
use hyper::Method;
use serde_json::{json, Value};
use std::sync::Arc;

/// Every API route (Go `HandleFunc` patterns). `GET` implies `HEAD`.
pub const ROUTES: &[(&str, &str)] = &[
    ("POST", "/api/login"),
    ("GET", "/api/session"),
    ("POST", "/api/logout"),
    ("GET", "/api/status"),
    ("GET", "/api/capabilities"),
    ("GET", "/api/hardware"),
    ("GET", "/api/speedtest"),
    ("GET", "/api/users"),
    ("GET", "/api/network"),
    ("GET", "/api/profile"),
    ("GET", "/api/modem"),
    ("GET", "/api/sms"),
    ("GET", "/api/services"),
    ("GET", "/api/logs"),
    ("GET", "/api/wireguard"),
    ("POST", "/api/wireguard/keys"),
    ("GET", "/api/openconnect"),
    ("GET", "/api/firewall"),
    ("GET", "/api/ttl"),
    ("GET", "/api/v2raya"),
    ("GET", "/api/v2raya/node"),
    ("GET", "/api/files"),
    ("GET", "/api/file"),
    ("POST", "/api/file"),
    ("GET", "/api/download"),
    ("POST", "/api/upload"),
    ("GET", "/api/storage"),
    ("GET", "/api/packages"),
    ("GET", "/api/processes"),
    ("GET", "/api/system"),
    ("GET", "/api/jobs"),
    ("GET", "/api/audit"),
    ("POST", "/api/action"),
    ("GET", "/api/backup"),
    ("POST", "/api/restore"),
    ("GET", "/api/calibration"),
    ("GET", "/api/terminal"),
    ("GET", "/"),
];

fn allowed_methods(path: &str) -> Vec<&'static str> {
    // "GET /" is the subtree catch-all in Go's mux, so GET and HEAD always match.
    let mut m: Vec<&'static str> = vec!["GET", "HEAD"];
    for (method, p) in ROUTES {
        if *p == path {
            m.push(method);
        }
    }
    m.sort();
    m.dedup();
    m
}

pub async fn dispatch(app: &Arc<App>, rq: Rq) -> Resp {
    let method: String = if rq.method == Method::HEAD { "GET".into() } else { rq.method.as_str().to_string() };
    let method = method.as_str();
    let path = rq.path.clone();
    let exact = ROUTES.iter().any(|(m, p)| *p == path && *m == method && path != "/");
    if exact {
        return call(app, method, &path, rq).await;
    }
    // Everything else is the "GET /" catch-all (static files, SPA fallback, unknown API).
    if method == "GET" {
        if path.starts_with("/api/") {
            return fail(404, "Unknown endpoint");
        }
        return serve_static(app, &path);
    }
    let allowed = allowed_methods(&path);
    let mut resp = text_status(405, "Method Not Allowed\n");
    crate::http::set_header(&mut resp, "allow", &allowed.join(", "));
    resp
}

async fn call(app: &Arc<App>, method: &str, path: &str, rq: Rq) -> Resp {
    match (method, path) {
        ("POST", "/api/login") => crate::auth::login(app, rq).await,
        ("GET", "/api/session") => crate::auth::session_info(app, rq).await,
        ("POST", "/api/logout") => crate::auth::logout(app, rq).await,
        ("GET", "/api/status") => status(app),
        ("GET", "/api/capabilities") => respond(&capabilities()),
        ("GET", "/api/hardware") => crate::hardware::hardware(app, rq).await,
        ("GET", "/api/speedtest") => crate::speedtest::speedtest_status(app, rq).await,
        ("GET", "/api/users") => crate::users::users(app, rq).await,
        ("GET", "/api/network") => respond(&network_data().await),
        ("GET", "/api/profile") => profile(rq).await,
        ("GET", "/api/modem") => respond(&crate::monitor::modem_data().await),
        ("GET", "/api/sms") => sms(rq).await,
        ("GET", "/api/services") => services().await,
        ("GET", "/api/logs") => logs(rq).await,
        ("GET", "/api/wireguard") => wireguard().await,
        ("POST", "/api/wireguard/keys") => crate::vpn_firewall::wireguard_keys(app, rq).await,
        ("GET", "/api/openconnect") => crate::openconnect::data(app, rq).await,
        ("GET", "/api/firewall") => firewall(app).await,
        ("GET", "/api/ttl") => respond(&json!({"ttl": crate::ttl::ttl_load(app), "active": crate::ttl::ttl_active().await})),
        ("GET", "/api/v2raya") => crate::v2raya::state(app, rq).await,
        ("GET", "/api/v2raya/node") => crate::v2raya::node_get(app, rq).await,
        ("GET", "/api/files") => crate::files::files(app, rq).await,
        ("GET", "/api/file") => crate::files::file_get(app, rq).await,
        ("POST", "/api/file") => crate::files::file_save(app, rq).await,
        ("GET", "/api/download") => crate::files::file_download(app, rq).await,
        ("POST", "/api/upload") => crate::files::file_upload(app, rq).await,
        ("GET", "/api/storage") => storage().await,
        ("GET", "/api/packages") => packages().await,
        ("GET", "/api/processes") => processes().await,
        ("GET", "/api/system") => system().await,
        ("GET", "/api/jobs") => jobs(app, rq),
        ("GET", "/api/audit") => respond(&json!({"output": read_text(app.state.join("audit.jsonl"))})),
        ("POST", "/api/action") => crate::actions::action(app, rq).await,
        ("GET", "/api/backup") => crate::backup::backup(app, rq).await,
        ("POST", "/api/restore") => crate::backup::restore(app, rq).await,
        ("GET", "/api/calibration") => crate::backup::calibration(app, rq).await,
        ("GET", "/api/terminal") => crate::terminal::terminal(app, rq).await,
        _ => fail(404, "Unknown endpoint"),
    }
}

fn status(app: &App) -> Resp {
    let inner = app.inner.lock().unwrap();
    respond(&json!({"system": inner.latest, "history": inner.samples}))
}

async fn profile(rq: Rq) -> Resp {
    let id = rq.query("uuid");
    if !crate::actions::valid_uuid(&id) {
        return fail(400, "Invalid connection UUID");
    }
    let (out, res) = run("nmcli", &["-t", "-f", "all", "connection", "show", "uuid", &id]).await;
    if res.is_err() {
        return fail(400, &out);
    }
    let mut values = serde_json::Map::new();
    for line in out.split('\n') {
        let f = split_nm(line);
        if f.len() >= 2 {
            values.insert(f[0].clone(), Value::String(f[1..].join(":")));
        }
    }
    respond(&values)
}

async fn sms(rq: Rq) -> Resp {
    let id = rq.query("id");
    if !crate::actions::numeric_id(&id) {
        return fail(400, "Invalid SMS ID");
    }
    respond(&json_output("mmcli", &["-s", &id, "-J"]).await)
}

async fn services() -> Resp {
    let (out, res) = run("systemctl", &["list-units", "--type=service", "--all", "--no-pager", "--plain", "--no-legend"]).await;
    if res.is_err() {
        return fail(500, &out);
    }
    let mut units = Vec::new();
    for line in clean_lines(&out) {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() >= 5 {
            units.push(json!({"name": f[0], "load": f[1], "active": f[2], "sub": f[3], "description": f[4..].join(" ")}));
        }
    }
    respond(&json!({"units": units, "unitFiles": output("systemctl", &["list-unit-files", "--type=service", "--no-pager", "--no-legend"]).await}))
}

async fn logs(rq: Rq) -> Resp {
    let unit = rq.query("unit");
    let lines = rq.query("lines").parse::<i64>().ok().filter(|n| (1..=2000).contains(n)).unwrap_or(200);
    let lines_s = lines.to_string();
    let mut args: Vec<&str> = vec!["--no-pager", "-n", &lines_s, "-o", "short-iso"];
    if !unit.is_empty() {
        if !crate::actions::valid_unit(&unit) {
            return fail(400, "Invalid unit name");
        }
        args.extend(["-u", &unit]);
    }
    if rq.query("kernel") == "1" {
        args.push("-k");
    }
    let priority = rq.query("priority");
    if !priority.is_empty() {
        if priority.parse::<i64>().is_err() {
            return fail(400, "Invalid priority");
        }
        args.extend(["-p", &priority]);
    }
    let (out, res) = run("journalctl", &args).await;
    respond(&json!({"output": out, "error": res.err().unwrap_or_default()}))
}

async fn wireguard() -> Resp {
    let mut configs = Vec::new();
    for p in glob("/etc/wireguard/*.conf") {
        let name = crate::util::base_of(&p);
        configs.push(json!({"name": name.strip_suffix(".conf").unwrap_or(&name), "config": read_text(&p)}));
    }
    let (out, res) = run("wg", &["show", "all"]).await;
    respond(&json!({"configs": configs, "status": out, "error": res.err().unwrap_or_default()}))
}

async fn firewall(app: &App) -> Resp {
    let (out, res) = run("nft", &["-a", "list", "ruleset"]).await;
    respond(&json!({"ruleset": out, "error": res.err().unwrap_or_default(), "managed": read_text(app.state.join("firewall.nft")), "forwarding": read_text("/proc/sys/net/ipv4/ip_forward")}))
}

fn partition_data() -> Vec<Value> {
    glob("/dev/disk/by-partlabel/*")
        .into_iter()
        .map(|p| {
            let real = std::fs::canonicalize(&p).map(|r| r.to_string_lossy().into_owned()).unwrap_or_default();
            json!({"name": crate::util::base_of(&p), "device": real})
        })
        .collect()
}

async fn storage() -> Resp {
    respond(&json!({
        "disks": json_output("lsblk", &["-J", "-b", "-o", "NAME,SIZE,TYPE,MOUNTPOINTS,FSTYPE,LABEL,RO"]).await,
        "df": output("df", &["-h"]).await, "mounts": read_text("/proc/mounts"), "partitions": partition_data(),
    }))
}

async fn packages() -> Resp {
    let (out, res) = run("dpkg-query", &["-W", "-f=${binary:Package}\t${Version}\t${db:Status-Abbrev}\n"]).await;
    let mut packages: Vec<Vec<&str>> = Vec::new();
    for line in clean_lines_ref(&out) {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() >= 3 && f[2].starts_with("ii") {
            packages.push(f);
        }
    }
    respond(&json!({"packages": packages, "error": res.err().unwrap_or_default()}))
}

fn clean_lines_ref(s: &str) -> Vec<&str> {
    s.split('\n').map(str::trim).filter(|l| !l.is_empty()).collect()
}

async fn processes() -> Resp {
    respond(&json!({"output": output("ps", &["-eo", "pid,ppid,user,%cpu,%mem,rss,etime,args", "--sort=-%cpu"]).await, "connections": output("ss", &["-tulpn"]).await}))
}

async fn system() -> Resp {
    respond(&json!({
        "hostname": read_text("/etc/hostname"), "time": output("timedatectl", &["show"]).await, "users": read_text("/etc/passwd"),
        "cron": output("crontab", &["-l"]).await, "ssh": output("sshd", &["-T"]).await,
        "sysctl": output("sysctl", &["net.ipv4.ip_forward", "net.ipv6.conf.all.forwarding"]).await,
        "capabilities": capabilities(), "version": crate::app::VERSION,
    }))
}

fn jobs(app: &App, rq: Rq) -> Resp {
    let inner = app.inner.lock().unwrap();
    let mut list: Vec<&crate::exec::Job> = inner.jobs.values().collect();
    list.sort_by_key(|j| std::cmp::Reverse(j.started));
    let mut selected = rq.query("selected");
    if selected.is_empty() {
        if let Some(first) = list.first() {
            selected = first.id.clone();
        }
    }
    // Send only the selected job's output, not 40 half-megabyte log buffers.
    let views: Vec<crate::exec::JobView> = list
        .iter()
        .map(|j| crate::exec::JobView {
            id: j.id.clone(),
            label: j.label.clone(),
            started: j.started,
            finished: j.finished,
            status: j.status.clone(),
            output: if j.id == selected { j.buf.text() } else { String::new() },
        })
        .collect();
    respond(&views)
}
