//! NetworkManager profiles, Wi-Fi, routes and forwarding (network_actions.go).
//!
//! NetworkManager profiles persist across reboots; `ip route` changes are
//! explicitly temporary. Persistent routes are edited on the connection profile.

use crate::actions::{valid_interface, valid_uuid, ActionRequest, Plan, ERR_UNKNOWN_ACTION};
use crate::exec::Step;
use crate::util::{atomic_write, choice, path_err, require};
use crate::wifi_persistence::wifi_autoconnect_step;

const PROFILE_PROPERTIES: &[&str] = &[
    "connection.id", "connection.autoconnect", "connection.autoconnect-priority", "connection.interface-name",
    "ipv4.method", "ipv4.addresses", "ipv4.gateway", "ipv4.dns", "ipv4.dns-search", "ipv4.ignore-auto-dns",
    "ipv4.routes", "ipv4.route-metric", "ipv4.never-default", "ipv4.may-fail", "ipv4.dhcp-client-id",
    "ipv6.method", "ipv6.addresses", "ipv6.gateway", "ipv6.dns", "ipv6.ignore-auto-dns", "ipv6.routes",
    "ipv6.route-metric", "ipv6.never-default", "802-11-wireless.ssid", "802-11-wireless.mode",
    "802-11-wireless.band", "802-11-wireless.channel", "802-11-wireless.hidden", "802-11-wireless.mtu",
    "802-11-wireless.cloned-mac-address", "802-11-wireless-security.key-mgmt", "802-11-wireless-security.psk",
    "802-3-ethernet.mtu", "802-3-ethernet.cloned-mac-address", "gsm.apn", "gsm.username", "gsm.password",
    "gsm.auto-config", "gsm.home-only", "gsm.pin", "gsm.network-id", "gsm.number",
];

fn parse_cidr(s: &str) -> bool {
    let Some((ip, bits)) = s.split_once('/') else { return false };
    let Ok(n) = bits.parse::<u32>() else { return false };
    match ip.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V4(_)) => n <= 32,
        Ok(std::net::IpAddr::V6(_)) => n <= 128,
        Err(_) => false,
    }
}

pub fn network_action(request: &ActionRequest) -> Plan {
    let p = |k: &str| request.p(k);
    match request.action.as_str() {
        "profile.reload" => Ok(vec![Step::cmd("nmcli", &["connection", "reload"])]),
        "profile.up" | "profile.down" | "profile.delete" => {
            if !valid_uuid(p("uuid")) {
                return Err("a valid connection UUID is required".into());
            }
            let verb = request.action.trim_start_matches("profile.");
            let change = Step::cmd("nmcli", &["--wait", "30", "connection", verb, "uuid", p("uuid")]);
            Ok(match verb {
                // Prefer only a successfully activated Wi-Fi profile at the next boot.
                "up" => vec![change, wifi_autoconnect_step(p("uuid"), "", true)],
                // Disable Wi-Fi autoconnect before disconnecting so it cannot race back.
                "down" => vec![wifi_autoconnect_step(p("uuid"), "", false), change],
                _ => vec![change],
            })
        }
        "profile.save" => {
            if !valid_uuid(p("uuid")) {
                return Err("a valid connection UUID is required".into());
            }
            let mut args = vec!["connection".to_string(), "modify".into(), "uuid".into(), p("uuid").into()];
            let mut keys: Vec<&String> = Vec::new();
            if let Some(params) = &request.params {
                for key in params.keys() {
                    if key == "uuid" {
                        continue;
                    }
                    if !PROFILE_PROPERTIES.contains(&key.as_str()) {
                        return Err(format!("unsupported profile property: {key}"));
                    }
                    keys.push(key);
                }
            }
            keys.sort();
            if keys.is_empty() {
                return Err("no profile properties supplied".into());
            }
            for key in keys {
                args.push(key.clone());
                args.push(p(key).into());
            }
            Ok(vec![Step::cmd_owned("nmcli", args)])
        }
        "profile.create" => {
            require(p("name"), "Connection name")?;
            if !valid_interface(p("interface")) {
                return Err("invalid interface name".into());
            }
            if !choice(p("type"), &["ethernet", "wifi", "gsm", "bridge", "vlan"]) {
                return Err("unsupported connection type".into());
            }
            let mut args: Vec<String> = ["connection", "add", "type", p("type"), "con-name", p("name"), "ifname", p("interface")].iter().map(|s| s.to_string()).collect();
            if p("type") == "wifi" {
                args.extend(["ssid".into(), p("ssid").into()]);
            }
            if p("type") == "gsm" {
                args.extend(["apn".into(), p("apn").into()]);
            }
            if p("type") == "vlan" {
                let id = p("vlan").parse::<i64>().ok().filter(|id| (1..=4094).contains(id));
                if id.is_none() || !valid_interface(p("parent")) {
                    return Err("VLAN needs a parent interface and ID 1\u{2013}4094".into());
                }
                args.extend(["dev".into(), p("parent").into(), "id".into(), p("vlan").into()]);
            }
            Ok(vec![Step::cmd_owned("nmcli", args)])
        }
        "wifi.scan" => Ok(vec![Step::cmd("nmcli", &["device", "wifi", "rescan"])]),
        "wifi.radio" => {
            if !choice(p("state"), &["on", "off"]) {
                return Err("state must be on or off".into());
            }
            Ok(vec![Step::cmd("nmcli", &["radio", "wifi", p("state")])])
        }
        "wifi.connect" => {
            let ssid = p("ssid");
            if ssid.is_empty() || ssid.len() > 32 {
                return Err("SSID must be 1\u{2013}32 bytes".into());
            }
            let mut args: Vec<String> = ["--wait", "35", "device", "wifi", "connect", ssid].iter().map(|s| s.to_string()).collect();
            if !p("password").is_empty() {
                args.extend(["password".into(), p("password").into()]);
            }
            if !p("interface").is_empty() {
                if !valid_interface(p("interface")) {
                    return Err("invalid interface".into());
                }
                args.extend(["ifname".into(), p("interface").into()]);
            }
            if p("hidden") == "yes" {
                args.extend(["hidden".into(), "yes".into()]);
            }
            Ok(vec![Step::cmd_owned("nmcli", args), wifi_autoconnect_step("", p("interface"), true)])
        }
        "wifi.hotspot" => crate::hotspot::hotspot_action(request),
        "route.add" | "route.delete" => {
            if p("destination") != "default" && !parse_cidr(p("destination")) {
                return Err("destination must be default or a CIDR network".into());
            }
            let mut args: Vec<String> = vec!["route".into(), request.action.trim_start_matches("route.").into(), p("destination").into()];
            if !p("gateway").is_empty() {
                if p("gateway").parse::<std::net::IpAddr>().is_err() {
                    return Err("invalid gateway".into());
                }
                args.extend(["via".into(), p("gateway").into()]);
            }
            if !valid_interface(p("interface")) {
                return Err("invalid interface".into());
            }
            args.extend(["dev".into(), p("interface").into()]);
            if !p("metric").is_empty() {
                if p("metric").parse::<u32>().is_err() {
                    return Err("invalid metric".into());
                }
                args.extend(["metric".into(), p("metric").into()]);
            }
            if p("ipv6") == "yes" {
                args.insert(0, "-6".into());
            }
            Ok(vec![Step::cmd_owned("ip", args)])
        }
        "forwarding" => {
            if !choice(p("value"), &["0", "1"]) {
                return Err("forwarding must be 0 or 1".into());
            }
            let data = format!("# Managed by OpenStick Console\nnet.ipv4.ip_forward={0}\nnet.ipv6.conf.all.forwarding={0}\n", p("value"));
            std::fs::create_dir_all("/etc/sysctl.d").map_err(|e| path_err("mkdir", "/etc/sysctl.d", &e))?;
            atomic_write("/etc/sysctl.d/90-openstick-webui.conf", data.as_bytes(), 0o644).map_err(|e| e.to_string())?;
            Ok(vec![Step::cmd("sysctl", &["-p", "/etc/sysctl.d/90-openstick-webui.conf"])])
        }
        _ => Err(ERR_UNKNOWN_ACTION.into()),
    }
}
