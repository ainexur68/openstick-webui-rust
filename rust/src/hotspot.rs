//! Wi-Fi access point planning (hotspot.go).
//!
//! The MF800H already has a trusted LAN bridge with USB, dnsmasq and NAT.
//! AP-mode Wi-Fi joins that bridge; Wi-Fi client and cellular never do. Keeping
//! management sockets bound to br0 therefore allows both downlinks, not uplinks.

use crate::actions::{valid_interface, valid_uuid, ActionRequest, Plan};
use crate::exec::Step;
use crate::util::{choice, fill_random, read_text};
use crate::wifi_persistence::wifi_autoconnect_step;
use std::net::IpAddr;

/// Addresses of one interface (`net.InterfaceByName(name).Addrs()`), or all of
/// them when `name` is None, via `getifaddrs`.
pub fn interface_addrs(name: Option<&str>) -> Vec<(String, IpAddr)> {
    let mut out = Vec::new();
    let mut ifap: *mut libc::ifaddrs = std::ptr::null_mut();
    // SAFETY: getifaddrs allocates a list that we free with freeifaddrs; we only read it.
    unsafe {
        if libc::getifaddrs(&mut ifap) != 0 {
            return out;
        }
        let mut cur = ifap;
        while !cur.is_null() {
            let ifa = &*cur;
            if !ifa.ifa_addr.is_null() {
                let ifname = std::ffi::CStr::from_ptr(ifa.ifa_name).to_string_lossy().into_owned();
                if name.is_none_or(|n| n == ifname) {
                    match (*ifa.ifa_addr).sa_family as i32 {
                        libc::AF_INET => {
                            let sa = &*(ifa.ifa_addr as *const libc::sockaddr_in);
                            out.push((ifname, IpAddr::from(sa.sin_addr.s_addr.to_ne_bytes())));
                        }
                        libc::AF_INET6 => {
                            let sa = &*(ifa.ifa_addr as *const libc::sockaddr_in6);
                            out.push((ifname, IpAddr::from(sa.sin6_addr.s6_addr)));
                        }
                        _ => {}
                    }
                }
            }
            cur = ifa.ifa_next;
        }
        libc::freeifaddrs(ifap);
    }
    out
}

pub fn hotspot_lan_bridge() -> Result<String, String> {
    if !read_text("/proc/device-tree/model").contains("MF800H") {
        return Ok(String::new());
    }
    if std::fs::metadata("/sys/class/net/br0/bridge").is_err() {
        return Err("MF800H LAN bridge br0 is unavailable; refusing an isolated hotspot without management access".into());
    }
    let addrs = interface_addrs(Some("br0"));
    if addrs.iter().any(|(_, ip)| *ip == IpAddr::from([192, 168, 100, 1])) {
        return Ok("br0".into());
    }
    Err("MF800H LAN bridge has no 192.168.100.1 management address".into())
}

pub fn hotspot_action(request: &ActionRequest) -> Plan {
    let p = |k: &str| request.p(k);
    if !valid_interface(p("interface")) {
        return Err("invalid wireless interface".into());
    }
    if p("ssid").is_empty() || p("ssid").len() > 32 {
        return Err("SSID must be 1\u{2013}32 bytes".into());
    }
    if p("security") != "open" && (p("password").len() < 8 || p("password").len() > 63) {
        return Err("WPA password must be 8\u{2013}63 characters".into());
    }
    let bridge = hotspot_lan_bridge()?;
    let mut id = [0u8; 16];
    fill_random(&mut id);
    id[6] = id[6] & 0x0f | 0x40;
    id[8] = id[8] & 0x3f | 0x80;
    let hex = |b: &[u8]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
    let uuid = format!("{}-{}-{}-{}-{}", hex(&id[..4]), hex(&id[4..6]), hex(&id[6..8]), hex(&id[8..10]), hex(&id[10..]));
    hotspot_steps(request, &bridge, &uuid)
}

/// NetworkManager settings for an AP security mode. WPA3 (SAE) is not offered:
/// WPA3 requires protected management frames, and the WCN36xx radio has no BIP
/// cipher, so clients would refuse the network.
pub fn hotspot_security(mode: &str, password: &str) -> Result<Vec<String>, String> {
    let list = |v: &[&str]| v.iter().map(|s| s.to_string()).collect();
    match mode {
        "" | "wpa2" => Ok(list(&["802-11-wireless-security.key-mgmt", "wpa-psk", "802-11-wireless-security.proto", "rsn", "802-11-wireless-security.pairwise", "ccmp", "802-11-wireless-security.group", "ccmp", "802-11-wireless-security.psk", password])),
        "wpa-wpa2" => Ok(list(&["802-11-wireless-security.key-mgmt", "wpa-psk", "802-11-wireless-security.proto", "wpa,rsn", "802-11-wireless-security.pairwise", "tkip,ccmp", "802-11-wireless-security.group", "tkip", "802-11-wireless-security.psk", password])),
        "open" => Ok(Vec::new()),
        _ => Err("unsupported security mode; this radio supports WPA2, WPA/WPA2 mixed or open".into()),
    }
}

pub fn hotspot_steps(request: &ActionRequest, bridge: &str, uuid: &str) -> Plan {
    let p = |k: &str| request.p(k);
    let security = hotspot_security(p("security"), p("password"))?;
    if bridge.is_empty() {
        // Preserve the legacy standalone/shared-AP behaviour on other devices.
        // "device wifi hotspot" always creates WPA2; other modes adjust it after.
        let password = if p("security") == "open" { "placeholder-removed-below" } else { p("password") };
        let mut args: Vec<String> = ["--wait", "30", "device", "wifi", "hotspot", "ifname", p("interface"), "con-name", "openstick-webui-ap", "ssid", p("ssid"), "password", password].iter().map(|s| s.to_string()).collect();
        if choice(p("band"), &["bg", "a"]) {
            args.extend(["band".into(), p("band").into()]);
        }
        let mut steps = vec![Step::cmd_owned("nmcli", args)];
        match p("security") {
            "open" => steps.push(Step::cmd("nmcli", &["connection", "modify", "openstick-webui-ap", "remove", "802-11-wireless-security"])),
            "wpa-wpa2" => {
                let mut modify: Vec<String> = ["connection", "modify", "openstick-webui-ap"].iter().map(|s| s.to_string()).collect();
                modify.extend(security);
                steps.push(Step::cmd_owned("nmcli", modify));
            }
            _ => {}
        }
        if steps.len() > 1 {
            steps.push(Step::cmd("nmcli", &["--wait", "30", "connection", "up", "openstick-webui-ap"]));
        }
        steps.push(wifi_autoconnect_step("", p("interface"), true));
        return Ok(steps);
    }
    if !valid_interface(bridge) || bridge == p("interface") || !valid_uuid(uuid) {
        return Err("invalid hotspot LAN bridge or profile identity".into());
    }
    // Add a new UUID rather than modifying/deleting an unfamiliar saved profile.
    // Do not give the Wi-Fi port its own IP/DHCP service: it inherits br0's LAN.
    // Keep it inactive until explicitly started; enable autoconnect only after
    // successful activation, so incomplete/failed creations cannot take the radio.
    let mut args: Vec<String> = [
        "connection", "add", "type", "wifi", "ifname", p("interface"), "con-name", "openstick-webui-ap", "connection.uuid", uuid,
        "connection.master", bridge, "connection.slave-type", "bridge", "ssid", p("ssid"),
        "802-11-wireless.mode", "ap", "connection.autoconnect", "no",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    args.extend(security);
    if choice(p("band"), &["bg", "a"]) {
        args.extend(["802-11-wireless.band".into(), p("band").into()]);
    }
    Ok(vec![
        Step::cmd_owned("nmcli", args),
        Step::cmd("nmcli", &["--wait", "30", "connection", "up", "uuid", uuid]),
        wifi_autoconnect_step(uuid, p("interface"), true),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "c45ef127-9d41-4c28-87fb-49ad65463d78";

    fn params(extra: &[(&str, &str)]) -> ActionRequest {
        ActionRequest::new("wifi.hotspot", extra)
    }

    #[test]
    fn hotspot_lan_plan() {
        let r = params(&[("interface", "wlan0"), ("ssid", "Test AP"), ("password", "not-a-real-password"), ("band", "bg")]);
        let steps = hotspot_steps(&r, "br0", ID).unwrap();
        assert_eq!(steps.len(), 3);
        let joined = steps[0].args.join(" ");
        for required in ["connection.master br0 connection.slave-type bridge", "802-11-wireless.mode ap", "802-11-wireless-security.key-mgmt wpa-psk", "connection.autoconnect no", &format!("connection.uuid {ID}")] {
            assert!(joined.contains(required), "bridged AP plan missing {required:?}");
        }
        assert!(!joined.contains("ipv4.method") && !joined.contains(" delete ") && !joined.contains(" modify "), "AP must inherit LAN addressing without changing existing profiles");
        assert_eq!(steps[1].args, vec!["--wait", "30", "connection", "up", "uuid", ID]);
        assert!(steps[2].run.is_some(), "must persist the hotspot boot preference after successful activation");
    }

    #[test]
    fn hotspot_legacy_plan() {
        let r = params(&[("interface", "wlan0"), ("ssid", "AP"), ("password", "testpass123"), ("band", "bg")]);
        let steps = hotspot_steps(&r, "", "").unwrap();
        assert!(steps.len() == 2 && steps[0].args.join(" ").contains("device wifi hotspot") && steps[1].run.is_some());
    }

    #[test]
    fn hotspot_security_modes() {
        let base = |security: &str| params(&[("interface", "wlan0"), ("ssid", "AP"), ("password", "testpass123"), ("band", "bg"), ("security", security)]);
        // Bridged: security settings go straight into "connection add".
        let steps = hotspot_steps(&base("wpa-wpa2"), "br0", ID).unwrap();
        let joined = steps[0].args.join(" ");
        assert!(joined.contains("802-11-wireless-security.proto wpa,rsn") && joined.contains("802-11-wireless-security.pairwise tkip,ccmp"), "mixed mode args: {joined}");
        let steps = hotspot_steps(&base("open"), "br0", ID).unwrap();
        assert!(!steps[0].args.join(" ").contains("802-11-wireless-security"), "open bridged AP must carry no security settings");
        // Legacy: "device wifi hotspot" makes WPA2, then a modify adjusts it.
        let steps = hotspot_steps(&base("open"), "", "").unwrap();
        assert_eq!(steps.len(), 4);
        assert_eq!(steps[1].args.join(" "), "connection modify openstick-webui-ap remove 802-11-wireless-security");
        assert!(steps[2].args.last().unwrap() == "openstick-webui-ap" && steps[2].args[3] == "up", "must reactivate: {:?}", steps[2].args);
        assert!(steps[3].run.is_some());
        let steps = hotspot_steps(&base("wpa-wpa2"), "", "").unwrap();
        assert_eq!(steps.len(), 4);
        assert!(steps[1].args.join(" ").starts_with("connection modify openstick-webui-ap 802-11-wireless-security.key-mgmt wpa-psk"));
        assert!(hotspot_steps(&base("wpa3"), "br0", ID).is_err(), "WPA3 must be rejected: the radio has no BIP cipher for protected management frames");
        assert_eq!(hotspot_steps(&base("wpa3"), "br0", ID).err().unwrap(), "unsupported security mode; this radio supports WPA2, WPA/WPA2 mixed or open");
    }

    #[test]
    fn hotspot_open_needs_no_password() {
        let r = params(&[("interface", "wlan0"), ("ssid", "AP"), ("security", "wpa2"), ("password", "short")]);
        assert!(hotspot_action(&r).err().is_some_and(|e| e.contains("password")), "WPA2 must require 8 characters");
    }

    /// Opt-in on the MF800H: create/inspect/delete only our own inactive profile.
    /// This validates the real NetworkManager command without switching the radio.
    #[tokio::test]
    async fn hotspot_lan_network_manager() {
        use crate::exec::{command, run, Cancel};
        if std::env::var("OPENSTICK_LIVE_HOTSPOT_PLAN_TEST").as_deref() != Ok("1") {
            return;
        }
        assert!(read_text("/proc/device-tree/model").contains("MF800H"), "live hotspot plan test is specific to MF800H");
        let r = params(&[("interface", "wlan0"), ("ssid", "OpenStick-inactive-test"), ("password", "not-a-real-password"), ("band", "bg")]);
        let steps = hotspot_action(&r).unwrap();
        assert_eq!(steps.len(), 3);
        let id = steps[1].args.last().unwrap().clone();
        assert!(valid_uuid(&id), "invalid test profile identity");
        let args: Vec<&str> = steps[0].args.iter().map(String::as_str).collect();
        let (out, res) = command(&Cancel::new(), Some(std::time::Duration::from_secs(20)), "", &steps[0].name, &args).await;
        assert!(res.is_ok(), "NetworkManager rejected bridged AP plan: {out}");
        let (shown, shown_res) = run("nmcli", &["-g", "connection.master,connection.slave-type,802-11-wireless.mode,connection.autoconnect", "connection", "show", "uuid", &id]).await;
        let (_, delete) = run("nmcli", &["connection", "delete", "uuid", &id]).await;
        assert!(delete.is_ok(), "failed to remove our own temporary profile {id}");
        assert!(shown_res.is_ok(), "cannot inspect temporary profile: {shown}");
        let fields = crate::util::clean_lines(&shown);
        assert!(fields.len() == 4 && fields[1] == "bridge" && fields[2] == "ap" && fields[3] == "no", "wrong AP/LAN role: {shown:?}");
        assert_eq!(fields[0], "br0", "not attached to the management LAN");
    }

    #[test]
    fn hotspot_rejects_unsafe_bridge() {
        let r = params(&[("interface", "wlan0")]);
        for bridge in ["-bad", "br0;reboot", "wlan0"] {
            assert!(hotspot_steps(&r, bridge, ID).is_err(), "unsafe bridge {bridge:?} accepted");
        }
    }
}
