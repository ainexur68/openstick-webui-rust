//! Metrics sampling and the shared data collectors (monitor.go).

use crate::app::{App, VERSION};
use crate::exec::{json_output, output};
use crate::modem_view::{bearer_view, ensure_signal_polling, newer_sms, signal_metrics, sms_ids, sms_message};
use crate::util::{available, clean_lines, glob, number, read_text, Time};
use serde::Serialize;
use serde_json::{json, Map, Value};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Default, Serialize)]
pub struct Sample {
    pub time: i64,
    pub cpu: f64,
    pub memory: f64,
    pub rx: f64,
    pub tx: f64,
    pub temperature: f64,
}

pub fn as_list(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}
pub fn string_value(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}
pub fn nested<'a>(v: &'a Value, keys: &[&str]) -> &'a Value {
    let mut cur = v;
    for k in keys {
        cur = cur.get(*k).unwrap_or(&Value::Null);
    }
    cur
}

pub async fn monitor(app: Arc<App>, mut stop: tokio::sync::watch::Receiver<bool>) {
    collect(&app);
    let mut ticker = tokio::time::interval(Duration::from_secs(5));
    ticker.tick().await;
    loop {
        tokio::select! {
            _ = stop.changed() => return,
            _ = ticker.tick() => collect(&app),
        }
    }
}

pub fn collect(app: &App) {
    let now = Time::now();
    let mut s = Sample { time: now.secs, ..Default::default() };
    let mut memory: BTreeMap<String, f64> = BTreeMap::new();
    for line in read_text("/proc/meminfo").split('\n') {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() > 1 {
            memory.insert(f[0].trim_end_matches(':').to_string(), number(f[1]) * 1024.0);
        }
    }
    let total = memory.get("MemTotal").copied().unwrap_or(0.0);
    if total > 0.0 {
        s.memory = 100.0 * (1.0 - memory.get("MemAvailable").copied().unwrap_or(0.0) / total);
    }
    let stat = read_text("/proc/stat");
    let cpu: Vec<u64> = stat.split('\n').next().map(|l| l.split_whitespace().skip(1).map(|x| x.parse::<u64>().unwrap_or(0)).collect()).unwrap_or_default();
    let mut inner = app.inner.lock().unwrap();
    if cpu.len() >= 8 && inner.last_cpu.len() >= 8 {
        let (mut total, mut idle) = (0u64, 0u64);
        for (i, (now_v, prev_v)) in cpu.iter().zip(inner.last_cpu.iter()).take(8).enumerate() {
            let d = now_v.wrapping_sub(*prev_v);
            total = total.wrapping_add(d);
            if i == 3 || i == 4 {
                idle = idle.wrapping_add(d);
            }
        }
        if total > 0 {
            s.cpu = 100.0 * total.wrapping_sub(idle) as f64 / total as f64;
        }
    }
    inner.last_cpu = cpu;
    let mut interfaces = Map::new();
    let mono = Instant::now();
    let elapsed = inner.last_sample.map(|t| mono.duration_since(t).as_secs_f64()).unwrap_or(0.0);
    for line in read_text("/proc/net/dev").split('\n') {
        let Some((name, rest)) = line.split_once(':') else { continue };
        let name = name.trim().to_string();
        let f: Vec<&str> = rest.split_whitespace().collect();
        if f.len() < 16 {
            continue;
        }
        let rx: u64 = f[0].parse().unwrap_or(0);
        let tx: u64 = f[8].parse().unwrap_or(0);
        let (mut r, mut t) = (0.0, 0.0);
        if let Some(prev) = inner.last_net.get(&name) {
            if elapsed > 0.0 && rx >= prev.0 && tx >= prev.1 {
                r = (rx - prev.0) as f64 / elapsed;
                t = (tx - prev.1) as f64 / elapsed;
            }
        }
        inner.last_net.insert(name.clone(), (rx, tx));
        interfaces.insert(name.clone(), json!({"rx": rx, "tx": tx, "rxRate": r, "txRate": t}));
        if name != "lo" && name != "usb0" && name != "usb1" {
            s.rx += r;
            s.tx += t;
        }
    }
    inner.last_sample = Some(mono);
    for p in glob("/sys/class/thermal/thermal_zone*/temp") {
        let v = number(&read_text(&p)) / 1000.0;
        if v > s.temperature {
            s.temperature = v;
        }
    }
    // SAFETY: statfs writes into the zeroed struct we pass.
    let (dt, da, df) = unsafe {
        let mut st: libc::statfs = std::mem::zeroed();
        let path = std::ffi::CString::new("/").unwrap();
        libc::statfs(path.as_ptr(), &mut st);
        let bs = st.f_bsize as u64;
        (st.f_blocks as u64 * bs, st.f_bavail as u64 * bs, st.f_bfree as u64 * bs)
    };
    let up = read_text("/proc/uptime").split_whitespace().next().map(number).unwrap_or(0.0);
    let load: Vec<String> = read_text("/proc/loadavg").split_whitespace().map(String::from).collect();
    let info = json!({
        "hostname": read_text("/etc/hostname"), "model": read_text("/proc/device-tree/model"),
        "kernel": read_text("/proc/sys/kernel/osrelease"), "os": read_text("/etc/os-release"),
        "uptime": up, "load": load, "memory": memory,
        "disk": {"total": dt, "available": da, "free": df},
        "interfaces": interfaces, "sample": s, "version": VERSION, "time": now.rfc3339(),
    });
    inner.latest = Some(info);
    inner.samples.push(s);
    if inner.samples.len() > 120 {
        let cut = inner.samples.len() - 120;
        inner.samples.drain(..cut);
    }
}

pub fn capabilities() -> Value {
    let mut m = Map::new();
    for name in ["nmcli", "mmcli", "wg", "wg-quick", "nft", "iptables", "apt-get", "journalctl", "systemctl", "ping", "traceroute", "tcpdump", "hostapd", "dnsmasq"] {
        m.insert(name.into(), Value::Bool(available(name)));
    }
    Value::Object(m)
}

/// nmcli's terse output escapes colons and backslashes with a backslash.
pub fn split_nm(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut b = String::new();
    let mut escaped = false;
    for r in line.chars() {
        if escaped {
            b.push(r);
            escaped = false;
        } else if r == '\\' {
            escaped = true;
        } else if r == ':' {
            fields.push(std::mem::take(&mut b));
        } else {
            b.push(r);
        }
    }
    if escaped {
        b.push('\\');
    }
    fields.push(b);
    fields
}

pub fn nm_rows(s: &str) -> Vec<Vec<String>> {
    clean_lines(s).iter().map(|l| split_nm(l)).collect()
}

pub async fn network_data() -> Value {
    let (bridge, bridge_error) = match crate::hotspot::hotspot_lan_bridge() {
        Ok(b) => (b, String::new()),
        Err(e) => (String::new(), e),
    };
    let management_url = if bridge.is_empty() { "" } else { "https://192.168.100.1" };
    let mut profiles = Vec::new();
    for f in nm_rows(&output("nmcli", &["-t", "-f", "NAME,UUID,TYPE,DEVICE,AUTOCONNECT", "connection", "show"]).await) {
        if f.len() >= 5 {
            profiles.push(json!({"name": f[0], "uuid": f[1], "type": f[2], "device": f[3], "autoconnect": f[4]}));
        }
    }
    json!({
        "hotspotBridge": bridge, "hotspotBridgeError": bridge_error, "managementURL": management_url,
        "interfaces": json_output("ip", &["-s", "-j", "address"]).await,
        "routes": json_output("ip", &["-j", "route", "show", "table", "all"]).await,
        "routes6": json_output("ip", &["-6", "-j", "route"]).await,
        "neighbors": json_output("ip", &["-j", "neigh"]).await,
        "profiles": profiles,
        "devices": nm_rows(&output("nmcli", &["-t", "-f", "DEVICE,TYPE,STATE,CONNECTION", "device"]).await),
        "wifi": nm_rows(&output("nmcli", &["-t", "-f", "IN-USE,SSID,SIGNAL,SECURITY,CHAN,FREQ,BSSID", "device", "wifi", "list", "--rescan", "no"]).await),
        "radio": output("nmcli", &["radio", "wifi"]).await,
        "dns": read_text("/etc/resolv.conf"), "forwarding": read_text("/proc/sys/net/ipv4/ip_forward"),
        "leases": lease_data(),
    })
}

fn lease_data() -> Vec<Value> {
    let mut result = Vec::new();
    let mut paths = glob("/var/lib/NetworkManager/*.leases");
    paths.extend(glob("/var/lib/misc/dnsmasq*.leases"));
    for path in paths {
        for line in clean_lines(&read_text(&path)) {
            let f: Vec<&str> = line.split_whitespace().collect();
            if f.len() >= 4 {
                result.push(json!({"expires": f[0], "mac": f[1], "ip": f[2], "hostname": f[3], "source": crate::util::base_of(&path)}));
            }
        }
    }
    result
}

pub async fn modem_data() -> Value {
    let list = json_output("mmcli", &["-L", "-J"]).await;
    let mut modems = Vec::new();
    for v in as_list(list.get("modem-list").unwrap_or(&Value::Null)) {
        let path = string_value(&v);
        if path.is_empty() {
            continue;
        }
        let data = json_output("mmcli", &["-m", &path, "-J"]).await;
        let generic = nested(&data, &["modem", "generic"]).clone();
        let sim = string_value(generic.get("sim").unwrap_or(&Value::Null));
        let mut entry = Map::new();
        entry.insert("path".into(), json!(path));
        entry.insert("data".into(), data);
        if !sim.is_empty() && sim != "--" {
            entry.insert("sim".into(), json_output("mmcli", &["-i", &sim, "-J"]).await);
        }
        let id = path.rsplit('/').next().unwrap_or("").to_string();
        let mut signal = signal_metrics(&json_output("mmcli", &["-m", &path, "--signal-get", "-J"]).await);
        if ensure_signal_polling(&id, &signal).await {
            signal = signal_metrics(&json_output("mmcli", &["-m", &path, "--signal-get", "-J"]).await);
        }
        entry.insert("signal".into(), signal.to_value());
        let mut messages = Vec::new();
        for sms in sms_ids(&json_output("mmcli", &["-m", &path, "--messaging-list-sms", "-J"]).await) {
            messages.push(sms_message(&sms, &json_output("mmcli", &["-s", &sms, "-J"]).await));
        }
        // Newest first; drafts have no timestamp and sort to the top.
        messages.sort_by(|a, b| {
            if newer_sms(a, b) {
                Ordering::Less
            } else if newer_sms(b, a) {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        });
        entry.insert("messages".into(), json!(messages));
        let mut bearers = Vec::new();
        for b in as_list(generic.get("bearers").unwrap_or(&Value::Null)) {
            let p = string_value(&b);
            if !p.is_empty() {
                bearers.push(bearer_view(&json_output("mmcli", &["-b", &p, "-J"]).await));
            }
        }
        entry.insert("bearers".into(), json!(bearers));
        modems.push(Value::Object(entry));
    }
    json!({"list": list, "modems": modems})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_manager_escaping() {
        assert_eq!(split_nm(r"*:Office\:WiFi:80:WPA2:6"), vec!["*", "Office:WiFi", "80", "WPA2", "6"]);
        assert_eq!(split_nm(r"a\\b::x"), vec![r"a\b", "", "x"]);
        assert_eq!(split_nm("::"), vec!["", "", ""]);
    }
}
