//! The network side of the proxy: the nftables table, the policy route and the
//! helper that systemd runs around the core (v2raya_net.go). Only the table
//! `inet openstick_v2raya` and one ip rule plus one route in table 100 are
//! ever touched.

use super::config::{BYPASS_CIDRS, FWMARK, MARK, PORT, RULE_PRIO, TABLE, TABLE_NAME};
use super::links::split_list;
use super::UNIT;
use crate::actions::valid_interface;
use crate::exec::{command, output, Cancel};
use crate::monitor::split_nm;
use crate::util::{clean_lines, read_text};
use std::fmt::Write;
use std::path::Path;
use std::time::{Duration, Instant};

/// Kernel modules that exist only for TPROXY. They are unloaded on stop so the
/// proxy costs nothing while it is not in use.
const MODULES: &[&str] = &["nft_tproxy", "nft_socket", "nf_tproxy_ipv4", "nf_tproxy_ipv6", "nf_socket_ipv4", "nf_socket_ipv6"];

/// Interfaces whose clients are proxied. `OPENSTICK_V2RAYA_LAN_IFACES`
/// overrides detection of NetworkManager shared connections.
pub async fn lan_interfaces() -> Vec<String> {
    if let Ok(v) = std::env::var("OPENSTICK_V2RAYA_LAN_IFACES") {
        if !v.is_empty() {
            return split_list(&v).into_iter().filter(|i| valid_interface(i)).collect();
        }
    }
    let mut set = std::collections::BTreeSet::new();
    for line in clean_lines(&output("nmcli", &["-t", "-f", "NAME,DEVICE", "connection", "show", "--active"]).await) {
        let f = split_nm(&line);
        if f.len() < 2 || f[1].is_empty() || f[1] == "lo" || !valid_interface(&f[1]) {
            continue;
        }
        if output("nmcli", &["-g", "ipv4.method", "connection", "show", &f[0]]).await == "shared" {
            set.insert(f[1].clone());
        }
    }
    set.into_iter().collect()
}

fn quote_list(items: &[String]) -> String {
    items.iter().map(|v| super::links::go_quote(v)).collect::<Vec<_>>().join(", ")
}

/// Renders the whole table. `cgroup`, when set, also exempts every socket of
/// the core's service even if a protocol ignores the socket mark.
pub fn nft_script(lan: &[String], own: bool, cgroup: &str) -> String {
    let mut b = String::new();
    let _ = write!(b, "destroy table inet {TABLE_NAME}\ntable inet {TABLE_NAME} {{\n");
    let _ = write!(b, "\tset bypass4 {{\n\t\ttype ipv4_addr\n\t\tflags interval\n\t\telements = {{ {} }}\n\t}}\n", BYPASS_CIDRS.join(", "));
    if !lan.is_empty() {
        let _ = write!(b, "\tset lan {{\n\t\ttype ifname\n\t\telements = {{ {} }}\n\t}}\n", quote_list(lan));
    }
    // Nothing legitimate ever connects to the TPROXY port itself: diverted
    // packets keep their original destination port and carry the mark.
    let _ = write!(b, "\tchain input {{\n\t\ttype filter hook input priority filter; policy accept;\n\t\tmeta l4proto {{ tcp, udp }} th dport {PORT} meta mark != {FWMARK} drop\n\t}}\n");
    b.push_str("\tchain prerouting {\n\t\ttype filter hook prerouting priority mangle; policy accept;\n");
    let _ = writeln!(b, "\t\tmeta l4proto tcp socket transparent 1 meta mark set {FWMARK} accept");
    let tproxy = format!("meta nfproto ipv4 meta l4proto {{ tcp, udp }} tproxy ip to :{PORT} meta mark set {FWMARK} accept");
    if !lan.is_empty() {
        // DNS first, to any address including the stick itself, so names are
        // resolved by the core and never leak to the carrier.
        let _ = writeln!(b, "\t\tiifname @lan meta nfproto ipv4 meta l4proto {{ tcp, udp }} th dport 53 tproxy ip to :{PORT} meta mark set {FWMARK} accept");
        let _ = write!(b, "\t\tiifname @lan ip daddr @bypass4 return\n\t\tiifname @lan {tproxy}\n");
    }
    if own {
        let _ = writeln!(b, "\t\tiifname \"lo\" meta mark {FWMARK} {tproxy}");
    }
    b.push_str("\t}\n");
    if own {
        let _ = write!(b, "\tchain output {{\n\t\ttype route hook output priority mangle; policy accept;\n\t\tmeta mark {MARK} return\n");
        if !cgroup.is_empty() {
            let _ = writeln!(b, "\t\tsocket cgroupv2 level 2 {} return", super::links::go_quote(cgroup));
        }
        b.push_str("\t\tct direction reply return\n\t\tip daddr @bypass4 return\n");
        let _ = write!(b, "\t\tmeta nfproto ipv4 meta l4proto {{ tcp, udp }} meta mark set {FWMARK}\n\t}}\n");
    }
    b.push_str("}\n");
    b
}

async fn net_run(name: &str, args: &[&str]) -> Result<(), String> {
    let (out, res) = command(&Cancel::new(), Some(Duration::from_secs(15)), "", name, args).await;
    res.map_err(|_| format!("{name} {}: {}", args.join(" "), out.trim()))
}

/// Whether a TCP socket listens on the port. /proc is used instead of
/// connecting, because a connection to the TPROXY inbound would be seen by the
/// core as a loop and logged as an error.
pub fn listening(port: i64) -> bool {
    let want = format!(":{port:04X}");
    ["/proc/net/tcp", "/proc/net/tcp6"].iter().any(|f| {
        read_text(f).split('\n').any(|line| {
            let fields: Vec<&str> = line.split_whitespace().collect();
            fields.len() > 3 && fields[3] == "0A" && fields[1].ends_with(&want)
        })
    })
}

async fn net_up(state: &str) -> Result<(), String> {
    let settings: super::config::Settings = std::fs::read(Path::new(state).join("v2raya").join("settings.json")).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default();
    let lan = lan_interfaces().await;
    if lan.is_empty() && !settings.own_traffic {
        return Err("no LAN interface with a shared connection was found, nothing to proxy".into());
    }
    // Open the gate only once the core listens, so clients never hit a closed port.
    let deadline = Instant::now() + Duration::from_secs(15);
    while !listening(PORT) {
        if Instant::now() > deadline {
            return Err(format!("the core did not open port {PORT} in time"));
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    let cgroup = if Path::new(&format!("/sys/fs/cgroup/system.slice/{UNIT}")).exists() { format!("system.slice/{UNIT}") } else { String::new() };
    let script = nft_script(&lan, settings.own_traffic, &cgroup);
    let mut rnd = [0u8; 5];
    crate::util::fill_random(&mut rnd);
    let file = std::env::temp_dir().join(format!("openstick-v2raya-{}.nft", rnd.iter().map(|b| format!("{b:02x}")).collect::<String>()));
    {
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&file).map_err(|e| crate::util::path_err("open", &file.to_string_lossy(), &e))?;
        std::io::Write::write_all(&mut f, script.as_bytes()).map_err(|e| e.to_string())?;
    }
    net_down(); // start from a clean slate, also after a crash
    let applied = net_run("nft", &["-f", &file.to_string_lossy()]).await;
    let _ = std::fs::remove_file(&file);
    applied?;
    let (fw, prio, table) = (FWMARK.to_string(), RULE_PRIO.to_string(), TABLE.to_string());
    if let Err(e) = net_run("ip", &["rule", "add", "fwmark", &fw, "priority", &prio, "lookup", &table]).await {
        net_down();
        return Err(e);
    }
    if let Err(e) = net_run("ip", &["route", "add", "local", "0.0.0.0/0", "dev", "lo", "table", &table]).await {
        net_down();
        return Err(e);
    }
    Ok(())
}

fn quiet(name: &str, args: &[&str]) -> bool {
    use std::process::{Command, Stdio};
    Command::new(name).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

/// Removes exactly what `net_up` added and unloads the TPROXY modules. Every
/// step is best effort so it is safe to run twice.
pub fn net_down() {
    quiet("nft", &["delete", "table", "inet", TABLE_NAME]);
    let (fw, prio, table) = (FWMARK.to_string(), RULE_PRIO.to_string(), TABLE.to_string());
    for _ in 0..8 {
        if !quiet("ip", &["rule", "del", "fwmark", &fw, "priority", &prio, "lookup", &table]) {
            break;
        }
    }
    quiet("ip", &["route", "flush", "table", &table]);
    let mut args = vec!["-r"];
    args.extend_from_slice(MODULES);
    quiet("modprobe", &args);
}

/// The hidden `openstick-webui v2raya-net up|down [--state DIR]` subcommand
/// run by the systemd unit. Returns the process exit code.
pub fn run(args: &[String]) -> i32 {
    if args.is_empty() {
        eprintln!("usage: v2raya-net up|down [--state DIR]");
        return 2;
    }
    // Go `flag` syntax: -state DIR, --state DIR, -state=DIR, --state=DIR.
    let mut state = "/var/lib/openstick-webui".to_string();
    let mut rest = args[1..].iter();
    while let Some(arg) = rest.next() {
        if !arg.starts_with('-') || arg == "-" || arg == "--" {
            if arg == "--" {
                rest.next();
            }
            break;
        }
        let body = arg.trim_start_matches('-');
        let (name, inline) = match body.split_once('=') {
            Some((n, v)) => (n, Some(v.to_string())),
            None => (body, None),
        };
        match name {
            "state" => match inline.or_else(|| rest.next().cloned()) {
                Some(v) => state = v,
                None => {
                    eprintln!("flag needs an argument: -state");
                    return 2;
                }
            },
            "h" | "help" => {
                eprintln!("usage: v2raya-net up|down [--state DIR]");
                return 2;
            }
            _ => {
                eprintln!("flag provided but not defined: -{name}");
                return 2;
            }
        }
    }
    match args[0].as_str() {
        "up" => {
            let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("v2raya-net up failed: {e}");
                    return 1;
                }
            };
            if let Err(e) = runtime.block_on(net_up(&state)) {
                eprintln!("v2raya-net up failed: {e}");
                return 1;
            }
        }
        "down" => net_down(),
        _ => return 2,
    }
    0
}
