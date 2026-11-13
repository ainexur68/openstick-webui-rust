//! Ports of v2raya_test.go, v2raya_config_test.go, v2raya_links_test.go,
//! v2raya_net_test.go and v2raya_e2e_test.go, plus comparisons with output of
//! the reference implementation stored in `tests/v2raya` (`golden.json`, `reference-state`).

use super::config::{build_proxy_config, BuildOptions, Rule, Settings};
use super::links::*;
use super::net::nft_script;
use super::*;
use crate::actions::{ActionRequest, ERR_UNKNOWN_ACTION};
use crate::exec::{Cancel, JobCtx, Out, Step};
use serde_json::{json, Value};

const TEST_UUID: &str = "a63d73a6-e8a4-4441-a00f-a0f7c888383a";

fn data_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/v2raya")
}

fn must_node(link: &str) -> Node {
    parse_proxy_link(link).unwrap_or_else(|e| panic!("{link}: {e}"))
}

fn stream(n: &Node) -> &Map<String, Value> {
    n.outbound.as_ref().unwrap()["streamSettings"].as_object().unwrap()
}

fn must_config(n: &Node) -> Value {
    build_proxy_config(&Settings { mode: "global".into(), ..Default::default() }, Some(n), &BuildOptions::default()).unwrap()
}

fn fixture_links() -> Vec<(&'static str, String)> {
    let u = TEST_UUID;
    vec![
        ("vless-tls", format!("vless://{u}@vl.example.com:443?security=tls&sni=vl.example.com&type=ws&path=%2Fw&host=vl.example.com#a")),
        ("vless-fp", format!("vless://{u}@vl.example.com:443?security=tls&sni=vl.example.com&fp=chrome&flow=xtls-rprx-vision#a")),
        ("vless-real", format!("vless://{u}@1.2.3.4:443?security=reality&sni=www.microsoft.com&fp=chrome&pbk=OKkXfBLUF3pTE8Aa1T9iQkQ8Ib5uK0CKa6s0gJ7bV3Y&sid=ab12&flow=xtls-rprx-vision#a")),
        ("vless-grpc", format!("vless://{u}@1.2.3.4:443?security=tls&sni=a.com&type=grpc&serviceName=s#a")),
        ("vless-xhttp", format!("vless://{u}@1.2.3.4:443?security=tls&sni=a.com&type=xhttp&path=%2Fx#a")),
        ("vless-hu", format!("vless://{u}@1.2.3.4:443?security=tls&sni=a.com&type=httpupgrade&path=%2Fx#a")),
        ("vless-kcp", format!("vless://{u}@192.168.5.242:443?type=kcp&headerType=wechat-video&seed=abc#a")),
        ("vless-http", format!("vless://{u}@192.168.5.242:443?type=tcp&headerType=http&host=a.com#a")),
        ("vmess-ws", format!("vmess://{u}@vm.example.com:443?type=ws&path=%2Fv&security=tls&sni=vm.example.com#a")),
        ("ss2022", "ss://2022-blake3-chacha20-poly1305:xy%2FtPULgFvbGf%2BYA3u%2BfmetPMgEbBPq%2FGEpTWNdDYWQ%3D@1.2.3.4:8388#a".into()),
        ("ss-gcm", "ss://aes-256-gcm:pw@1.2.3.4:8388#a".into()),
        ("trojan", "trojan://pw@tr.example.com:443?sni=tr.example.com#a".into()),
        ("socks", "socks5://u:p@1.2.3.4:1080#a".into()),
        ("http", "https://u:p@proxy.example.com:8443#a".into()),
        ("hy2", format!("hysteria2://pw@1.2.3.4:443?sni=hy.example.com&obfs=salamander&obfs-password=o&pinSHA256={}#a", "ab".repeat(32))),
        ("tuic", format!("tuic://{u}:pw@1.2.3.4:443?sni=t.example.com&alpn=h3#a")),
        ("juicity", format!("juicity://{u}:pw@1.2.3.4:443?sni=j.example.com#a")),
        ("anytls", "anytls://pw@1.2.3.4:443?sni=a.example.com#a".into()),
        ("wireguard", "wireguard://yAnz5TF%2BlXXJte14tji3zlMNq%2Bhd2rYUIgJBgB3fBmk%3D@1.2.3.4:51820?publickey=xTIBA5rboUvnH4htodjb6e697QjLERt1NAB4mZqp8Dg%3D&address=10.0.0.2%2F32&reserved=1,2,3#a".into()),
    ]
}

fn fixture(name: &str) -> String {
    fixture_links().into_iter().find(|(n, _)| *n == name).unwrap().1
}

fn b64(s: &str) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(s)
}

fn b64url_raw(s: &str) -> String {
    use base64::Engine;
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(s)
}

fn settings_of(mode: &str) -> Settings {
    Settings { mode: mode.into(), ..Default::default() }
}

fn ctx() -> JobCtx {
    JobCtx { cancel: Cancel::new(), out: Out::new(1 << 16) }
}

async fn run_steps(steps: Vec<Step>, ctx: &JobCtx) -> Result<(), String> {
    for s in steps {
        if let Some(f) = s.run {
            f(ctx.clone()).await?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// v2raya_links_test.go
// ---------------------------------------------------------------------------

#[test]
fn vmess_json_and_aead() {
    let j = json!({"v": "2", "ps": "tokyo", "add": "v.example.com", "port": "443", "id": TEST_UUID, "aid": "0", "scy": "auto", "net": "ws", "type": "none", "host": "cdn.example.com", "path": "/ray", "tls": "tls", "sni": "v.example.com", "alpn": "h2,http/1.1"});
    let n = must_node(&format!("vmess://{}", b64(&j.to_string())));
    assert!(n.name == "tokyo" && n.protocol == "vmess" && n.transport == "ws" && n.security == "tls", "{n:?}");
    let tls = &stream(&n)["tlsSettings"];
    assert!(tls["fingerprint"] == "unsafe" && !n.browser_fp, "no fp must default to native TLS: {tls}");
    let ws = &stream(&n)["wsSettings"];
    assert!(ws["path"] == "/ray" && ws["headers"]["Host"] == "cdn.example.com", "ws settings {ws}");
    let a = must_node(&format!("vmess://chacha20-poly1305:{TEST_UUID}@h.example.com:8443?type=grpc&serviceName=gs&security=tls&sni=h.example.com&fp=chrome#aead"));
    assert!(a.name == "aead" && a.transport == "grpc" && a.browser_fp, "aead node {a:?}");
    let user = &a.outbound.as_ref().unwrap()["settings"]["vnext"][0]["users"][0];
    assert!(user["id"] == TEST_UUID && user["security"] == "chacha20-poly1305", "aead user {user}");
}

#[test]
fn vless_reality_and_flow() {
    let n = must_node(&format!("vless://{TEST_UUID}@r.example.com:443?encryption=none&flow=xtls-rprx-vision&security=reality&sni=www.microsoft.com&fp=firefox&pbk=OKkXfBLUF3pTE8Aa1T9iQkQ8Ib5uK0CKa6s0gJ7bV3Y&sid=ab12&spx=%2F&pqv=abc&type=tcp#reality"));
    assert!(n.security == "reality" && n.browser_fp && n.unsupported.is_empty(), "{n:?}");
    let r = &stream(&n)["realitySettings"];
    assert!(r["fingerprint"] == "firefox" && r["shortId"] == "ab12" && r["spiderX"] == "/" && r["mldsa65Verify"] == "abc", "reality {r}");
    let bad = must_node(&format!("vless://{TEST_UUID}@r.example.com:443?flow=xtls-rprx-vision&type=ws&security=tls#x"));
    assert!(!bad.unsupported.is_empty(), "flow with ws must be rejected");
}

#[test]
fn vless_transports() {
    for (query, transport, key) in [
        ("type=xhttp&path=%2Fx&mode=packet-up&host=h.example.com", "xhttp", "xhttpSettings"),
        ("type=splithttp&path=%2Fx", "xhttp", "xhttpSettings"),
        ("type=httpupgrade&path=%2Fu", "httpupgrade", "httpupgradeSettings"),
        ("type=kcp&headerType=wechat-video&seed=abc", "kcp", "kcpSettings"),
        ("type=tcp&headerType=http&host=a.com&path=%2F", "tcp+http", "tcpSettings"),
        ("type=raw", "tcp", ""),
    ] {
        let n = must_node(&format!("vless://{TEST_UUID}@v.example.com:443?security=tls&sni=v.example.com&{query}"));
        assert!(n.transport == transport && n.unsupported.is_empty(), "{query}: {n:?}");
        if !key.is_empty() {
            assert!(stream(&n).get(key).is_some(), "{query}: missing {key}");
        }
    }
    for q in ["type=h2", "type=quic", "type=http"] {
        let n = must_node(&format!("vless://{TEST_UUID}@v.example.com:443?security=tls&{q}"));
        assert!(!n.unsupported.is_empty(), "{q} must be unsupported");
    }
}

#[test]
fn insecure_needs_pin() {
    let n = must_node("trojan://secret@t.example.com:443?allowInsecure=1&sni=t.example.com#t");
    assert!(!n.unsupported.is_empty(), "insecure without pin must be reported");
    let pin = "ab".repeat(32);
    let n = must_node(&format!("trojan://secret@t.example.com:443?allowInsecure=1&pinSHA256={}#t", pin.to_uppercase()));
    assert!(n.unsupported.is_empty() && stream(&n)["tlsSettings"]["pinnedPeerCertSha256"] == pin.as_str(), "{n:?}");
}

#[test]
fn trojan_and_go() {
    let n = must_node("trojan://pa%24s@t.example.com:443?sni=t.example.com&type=ws&path=%2Ft&host=t.example.com&fp=chrome#trojan");
    let srv = &n.outbound.as_ref().unwrap()["settings"]["servers"][0];
    assert!(srv["password"] == "pa$s" && n.security == "tls" && n.browser_fp, "{n:?} {srv}");
    let g = must_node("trojan-go://pw@g.example.com:443?sni=g.example.com&type=ws&host=g.example.com&path=%2Fgo#go");
    assert!(g.protocol == "trojan" && g.transport == "ws", "{g:?}");
    assert!(!must_node("trojan-go://pw@g.example.com:443?encryption=ss%3Baes-256-gcm%3Apw").unsupported.is_empty(), "trojan-go encryption must be unsupported");
}

#[test]
fn shadowsocks() {
    let userinfo = b64url_raw("aes-256-gcm:pass word");
    let n = must_node(&format!("ss://{userinfo}@s.example.com:8388#ss%20node"));
    let srv = &n.outbound.as_ref().unwrap()["settings"]["servers"][0];
    assert!(n.name == "ss node" && srv["method"] == "aes-256-gcm" && srv["password"] == "pass word", "{srv}");
    let legacy = b64("chacha20-ietf-poly1305:pw@10.1.2.3:443");
    let n = must_node(&format!("ss://{legacy}#legacy"));
    assert!(n.server == "10.1.2.3" && n.port == 443, "{n:?}");
    let n = must_node("ss://2022-blake3-aes-128-gcm:YctPZ6U7xPPcU%2Bgp3u%2B0tx%2FtRizJN9K8y%2BuKlW2qjlI%3D@[2001:db8::1]:8388#v6");
    let srv = &n.outbound.as_ref().unwrap()["settings"]["servers"][0];
    assert!(srv["method"] == "2022-blake3-aes-128-gcm" && srv["password"] == "YctPZ6U7xPPcU+gp3u+0tx/tRizJN9K8y+uKlW2qjlI=" && n.server == "2001:db8::1", "{srv}");
    let stream_cipher = b64url_raw("rc4-md5:pw");
    assert!(!must_node(&format!("ss://{stream_cipher}@s.example.com:8388")).unsupported.is_empty(), "stream ciphers must be rejected");
    assert!(!must_node(&format!("ss://{userinfo}@s.example.com:8388/?plugin=obfs-local%3Bobfs%3Dhttp")).unsupported.is_empty(), "obfs plugin must be unsupported");
    let w = must_node(&format!("ss://{userinfo}@s.example.com:443/?plugin=v2ray-plugin%3Btls%3Bhost%3Dcdn.example.com%3Bpath%3D%2Fws"));
    assert!(w.transport == "ws" && w.security == "tls", "{w:?}");
}

#[test]
fn socks_and_http() {
    let n = must_node("socks5://user:pw@1.2.3.4:1080#s");
    let srv = &n.outbound.as_ref().unwrap()["settings"]["servers"][0];
    assert!(n.protocol == "socks" && srv["users"][0]["pass"] == "pw", "{srv}");
    let n = must_node(&format!("socks://{}@1.2.3.4:1080", b64("user:pw")));
    assert!(!n.outbound.as_ref().unwrap()["settings"]["servers"][0]["users"].is_null(), "base64 socks credentials");
    let h = must_node("https://u:p@proxy.example.com:8443#h");
    assert!(h.protocol == "http" && h.security == "tls", "{h:?}");
    assert_eq!(must_node("http://proxy.example.com:8080").security, "none");
}

#[test]
fn hysteria2() {
    let pin = format!("{}AB", "AB:".repeat(31));
    let n = must_node(&format!("hysteria2://auth%3Apw@h.example.com:443,20000-30000/?sni=h.example.com&obfs=salamander&obfs-password=obfs&pinSHA256={pin}#hy"));
    assert!(n.port == 443 && n.unsupported.is_empty(), "{n:?}");
    let s = stream(&n);
    assert!(s["hysteriaSettings"]["auth"] == "auth:pw" && !s["finalmask"].is_null(), "{s:?}");
    let tls = &s["tlsSettings"];
    assert!(tls["alpn"][0] == "h3" && tls["pinnedPeerCertSha256"] == "ab".repeat(32).as_str(), "{tls}");
    assert!(!must_node("hy2://pw@h.example.com:443?insecure=1").unsupported.is_empty(), "hy2 insecure without pin");
}

#[test]
fn tuic_juicity_anytls_wireguard() {
    let n = must_node(&format!("tuic://{TEST_UUID}:pw@t.example.com:443?congestion_control=bbr&udp_relay_mode=native&alpn=h3&sni=t.example.com#tuic"));
    let s = &n.outbound.as_ref().unwrap()["settings"];
    assert!(s["address"] == "t.example.com:443" && s["uuid"] == TEST_UUID && s["password"] == "pw" && n.unsupported.is_empty(), "{s}");
    let j = must_node(&format!("juicity://{TEST_UUID}:pw@j.example.com:443?congestion_control=bbr&sni=j.example.com&allow_insecure=0#j"));
    assert_eq!(j.outbound.as_ref().unwrap()["settings"]["address"], "j.example.com:443");
    let a = must_node("anytls://secret@a.example.com:443?sni=a.example.com#any");
    let a_s = &a.outbound.as_ref().unwrap()["settings"];
    assert!(a_s["password"] == "secret" && a_s["address"] == "a.example.com" && a_s["port"] == 443, "{a_s}");
    let w = must_node("wireguard://yAnz5TF%2BlXXJte14tji3zlMNq%2Bhd2rYUIgJBgB3fBmk%3D@w.example.com:51820?publickey=xTIBA5rboUvnH4htodjb6e697QjLERt1NAB4mZqp8Dg%3D&address=10.0.0.2%2F32&mtu=1280&reserved=1,2,3#wg");
    let ws = &w.outbound.as_ref().unwrap()["settings"];
    assert!(ws["secretKey"] == "yAnz5TF+lXXJte14tji3zlMNq+hd2rYUIgJBgB3fBmk=" && !ws["reserved"].is_null(), "{ws}");
    assert!(!must_node("wg://k@w.example.com:51820").unsupported.is_empty(), "wireguard without public key");
}

#[test]
fn unknown_and_unsupported_schemes() {
    assert!(parse_proxy_link("ftp://x").is_err(), "unknown scheme");
    let n = parse_proxy_link("ssr://abc").unwrap();
    assert!(!n.unsupported.is_empty());
    assert!(!parse_proxy_link("hysteria://h.example.com:1").unwrap().unsupported.is_empty(), "hysteria 1");
    assert!(parse_proxy_link("vless://nohost").is_err(), "invalid vless");
}

#[test]
fn subscription_formats() {
    let links = format!("vless://{TEST_UUID}@a.example.com:443?security=tls#a\ntrojan://pw@b.example.com:443#b\nbogus://x\n");
    let (plain, problems) = parse_subscription(links.as_bytes()).unwrap();
    assert!(plain.len() == 2 && problems.len() == 1, "plain {plain:?} {problems:?}");
    let (enc, _) = parse_subscription(b64(&links).as_bytes()).unwrap();
    assert_eq!(enc.len(), 2);
    let clash = format!(
        r#"
port: 7890
proxies:
  - {{name: "ss1", type: ss, server: 1.2.3.4, port: 8388, cipher: aes-128-gcm, password: pw}}
  - name: vm
    type: vmess
    server: v.example.com
    port: 443
    uuid: {u}
    alterId: 0
    cipher: auto
    tls: true
    servername: v.example.com
    network: ws
    ws-opts:
      path: /p
      headers: {{Host: v.example.com}}
  - name: vl
    type: vless
    server: r.example.com
    port: 443
    uuid: {u}
    tls: true
    flow: xtls-rprx-vision
    servername: www.microsoft.com
    client-fingerprint: chrome
    reality-opts: {{public-key: OKkXfBLUF3pTE8Aa1T9iQkQ8Ib5uK0CKa6s0gJ7bV3Y, short-id: ab12}}
  - {{name: hy, type: hysteria2, server: h.example.com, port: 443, password: pw, sni: h.example.com}}
  - {{name: tu, type: tuic, server: t.example.com, port: 443, uuid: {u}, password: pw}}
  - {{name: old, type: ssr, server: 1.2.3.4, port: 1}}
"#,
        u = TEST_UUID
    );
    let (nodes, problems) = parse_subscription(clash.as_bytes()).unwrap();
    assert!(nodes.len() == 5 && problems.len() == 1, "clash {} {problems:?}", nodes.len());
    assert!(nodes[2].security == "reality" && nodes[1].transport == "ws", "{:?} {:?}", nodes[1], nodes[2]);
    assert!(parse_subscription(b"  ").is_err(), "empty subscription");
    assert!(parse_subscription(b"<html>login</html>").is_err(), "html page");
}

// ---------------------------------------------------------------------------
// v2raya_config_test.go
// ---------------------------------------------------------------------------

#[test]
fn native_tls_default_and_toggle() {
    let plain = must_node(&fixture("vless-tls"));
    let b = must_config(&plain).to_string();
    assert!(b.contains(r#""fingerprint":"unsafe""#), "no fp link must use native TLS: {b}");
    let mut fp = must_node(&fixture("vless-fp"));
    assert!(fp.browser_fp, "fp link must be flagged");
    assert!(must_config(&fp).to_string().contains(r#""fingerprint":"chrome""#), "fp must be kept");
    fp.native_tls = true;
    assert!(must_config(&fp).to_string().contains(r#""fingerprint":"unsafe""#));
    assert_eq!(stream(&fp)["tlsSettings"]["fingerprint"], "chrome", "toggle must override at generation time only");
}

#[test]
fn routing_rules() {
    let n = must_node(&fixture("trojan"));
    let rule = |kind: &str, values: &str, outbound: &str| Rule { kind: kind.into(), values: values.into(), outbound: outbound.into() };
    let mut s = Settings { mode: "rules".into(), rules: Some(vec![rule("domain", "example.cn, full:a.example.com", "direct"), rule("ip", "8.8.8.0/24 1.1.1.1", "block")]), ..Default::default() };
    let cfg = build_proxy_config(&s, Some(&n), &BuildOptions { geo: false, direct_dns: vec!["9.9.9.9".into()] }).unwrap();
    let b = cfg.to_string();
    for want in [r#""domain:example.cn""#, r#""full:a.example.com""#, r#""8.8.8.0/24""#, r#""address":"9.9.9.9""#, r#""full:tr.example.com""#, r#""action":"hijack""#, r#""tproxy":"tproxy""#] {
        assert!(b.contains(want), "missing {want} in {b}");
    }
    // Global mode ignores custom rules.
    s.mode = "global".into();
    let cfg = build_proxy_config(&s, Some(&n), &BuildOptions::default()).unwrap();
    assert!(!cfg.to_string().contains("example.cn"), "global mode must ignore custom rules");
    for bad in [rule("ip", "999.1.1.1", "direct"), rule("ip", "geoip:cn", "direct"), rule("domain", "geosite:cn", "direct"), rule("domain", "a\"b", "direct"), rule("domain", "a.com", "elsewhere"), rule("domain", " ", "direct")] {
        let s = Settings { mode: "rules".into(), rules: Some(vec![bad.clone()]), ..Default::default() };
        assert!(build_proxy_config(&s, Some(&n), &BuildOptions::default()).is_err(), "rule {bad:?} must be rejected");
    }
    let s = Settings { mode: "rules".into(), rules: Some(vec![rule("ip", "geoip:cn", "direct")]), ..Default::default() };
    build_proxy_config(&s, Some(&n), &BuildOptions { geo: true, direct_dns: vec![] }).unwrap();
}

#[test]
fn unsupported_node_refused() {
    let n = must_node(&format!("vless://{TEST_UUID}@a.example.com:443?type=h2&security=tls"));
    assert!(build_proxy_config(&settings_of("global"), Some(&n), &BuildOptions::default()).is_err(), "unsupported node must not produce a config");
    assert_eq!(build_proxy_config(&settings_of("global"), None, &BuildOptions::default()).unwrap_err(), "select a node first");
}

/// OPENSTICK_V2RAYA_FIXTURES=dir writes one config per protocol so they can be
/// validated with `v2raya_core run -test` on the device.
#[test]
fn write_fixtures() {
    let Ok(dir) = std::env::var("OPENSTICK_V2RAYA_FIXTURES") else { return };
    for (name, link) in fixture_links() {
        let n = must_node(&link);
        assert!(n.unsupported.is_empty(), "{name}: {}", n.unsupported);
        std::fs::write(Path::new(&dir).join(format!("{name}.json")), go_pretty(&must_config(&n))).unwrap();
    }
}

// ---------------------------------------------------------------------------
// v2raya_net_test.go
// ---------------------------------------------------------------------------

#[test]
fn nft_script_contents() {
    let s = nft_script(&["usb0".into(), "wlan0".into()], true, "system.slice/openstick-v2raya.service");
    for want in [
        "destroy table inet openstick_v2raya", r#"elements = { "usb0", "wlan0" }"#, "tproxy ip to :52345",
        "th dport 53", "socket transparent 1", "type route hook output", "socket cgroupv2 level 2", "ct direction reply return",
        "10.0.0.0/8", "100.64.0.0/10", "169.254.0.0/16", "224.0.0.0/4", "meta mark != 1 drop",
    ] {
        assert!(s.contains(want), "missing {want:?}\n{s}");
    }
    // DNS must be diverted before the private range is skipped.
    assert!(s.find("th dport 53").unwrap() < s.find("ip daddr @bypass4 return").unwrap(), "DNS rule must precede the bypass rule");
    let lan_only = nft_script(&["usb0".into()], false, "");
    assert!(!lan_only.contains("chain output") && !lan_only.contains(r#"iifname "lo""#), "own traffic rules must be absent when disabled\n{lan_only}");
    assert!(!lan_only.contains("openstick_webui") && !lan_only.contains("flush ruleset"), "only the proxy table may be touched");
    if let Ok(out) = std::env::var("OPENSTICK_V2RAYA_NFT_OUT") {
        std::fs::write(out, &s).unwrap();
    }
}

/// Everything that depends on `OPENSTICK_V2RAYA_LAN_IFACES` or compares with
/// the Go unit text runs in one test so the variable is never raced.
#[tokio::test(flavor = "current_thread")]
async fn lan_override_and_unit_text() {
    std::env::remove_var("OPENSTICK_V2RAYA_LAN_IFACES");
    let u = unit_text("/usr/local/bin/openstick-webui", "/var/lib/openstick-webui");
    for want in [
        "GOMEMLIMIT=40MiB", "MemoryMax=96M", "Restart=on-failure",
        "ExecStart=/usr/local/bin/v2raya_core run -c /var/lib/openstick-webui/v2raya/config.json",
        "ExecStartPost=/usr/local/bin/openstick-webui v2raya-net up --state /var/lib/openstick-webui",
        "ExecStopPost=-/usr/local/bin/openstick-webui v2raya-net down --state /var/lib/openstick-webui",
    ] {
        assert!(u.contains(want), "missing {want:?}");
    }
    assert!(u.contains("[Install]"), "autostart needs an [Install] section; the unit is never enabled unless the user asks");
    let golden = golden();
    assert_eq!(u, golden["units"][0].as_str().unwrap());

    std::env::set_var("OPENSTICK_V2RAYA_LAN_IFACES", "veth-a, usb0,bad name");
    assert_eq!(net::lan_interfaces().await, vec!["veth-a", "usb0"]);
    std::env::set_var("OPENSTICK_V2RAYA_LAN_IFACES", "usb0,veth-a");
    assert_eq!(unit_text("/opt/x y/openstick-webui", "/var/lib/x"), golden["units"][1].as_str().unwrap());
    assert!(unit_text("/x", "/y").contains("Environment=OPENSTICK_V2RAYA_LAN_IFACES=usb0,veth-a\n"));
    std::env::remove_var("OPENSTICK_V2RAYA_LAN_IFACES");
}

#[test]
fn net_subcommand_usage_errors() {
    assert_eq!(net::run(&[]), 2);
    assert_eq!(net::run(&["sideways".into()]), 2);
    assert_eq!(net::run(&["up".into(), "--bogus".into()]), 2);
    assert_eq!(net::run(&["up".into(), "--state".into()]), 2);
    assert_eq!(net::run(&["down".into(), "-h".into()]), 2);
}

// ---------------------------------------------------------------------------
// v2raya_test.go
// ---------------------------------------------------------------------------

#[test]
fn subscription_url() {
    for ok in ["https://example.com/sub?token=1", "http://10.0.0.1/s"] {
        normalize_subscription_url(ok).unwrap_or_else(|e| panic!("{ok}: {e}"));
    }
    assert_eq!(normalize_subscription_url("sub://aHR0cHM6Ly9leGFtcGxlLmNvbS9zdWI#name").unwrap(), "https://example.com/sub");
    for bad in ["ftp://x/y", "javascript:alert(1)", "https://", "sub://!!!", ""] {
        assert!(normalize_subscription_url(bad).is_err(), "{bad:?} must be rejected");
    }
}

fn node(id: &str, sub: &str) -> Node {
    Node { id: id.into(), sub: sub.into(), ..Default::default() }
}

#[test]
fn merge_keeps_user_choices() {
    let old = vec![
        Node { native_tls: true, latency: 40, ..node("aaaa1111", "s1") },
        Node { edited: true, name: "mine".into(), ..node("bbbb2222", "s1") },
        node("cccc3333", "s1"),
        node("dddd4444", ""),
    ];
    let fresh = vec![Node { name: "a".into(), ..node("aaaa1111", "") }, Node { name: "b".into(), ..node("bbbb2222", "") }, node("eeee5555", ""), node("dddd4444", "")];
    let got = merge_nodes(old, "s1", fresh);
    let by_id = |id: &str| got.iter().find(|n| n.id == id);
    assert!(got.len() == 4 && by_id("cccc3333").is_none(), "removed upstream nodes must disappear, got {}", got.len());
    assert!(by_id("aaaa1111").unwrap().native_tls && by_id("aaaa1111").unwrap().latency == 40 && by_id("bbbb2222").unwrap().name == "mine", "user choices must survive a refresh");
    assert_eq!(by_id("dddd4444").unwrap().sub, "", "manual nodes stay manual");
}

#[test]
fn manual_import_only_adds() {
    let old = vec![node("aaaa1111", ""), node("bbbb2222", "s1")];
    let got = merge_nodes(old, "", vec![node("cccc3333", ""), node("aaaa1111", "")]);
    assert_eq!(got.len(), 3, "pasted links must be added to the list");
}

#[tokio::test(flavor = "current_thread")]
async fn set_clock_bounds() {
    let app = crate::test_support::test_app();
    let act = |epoch: &str| ActionRequest::new("v2raya.setclock", &[("epoch", epoch)]);
    assert!(action(&app, &act("100")).await.is_err(), "ancient time must be rejected");
    assert!(action(&app, &act("99999999999")).await.is_err(), "far future must be rejected");
    let steps = action(&app, &act(&Time::now().secs.to_string())).await.unwrap();
    assert!(steps.len() == 1 && steps[0].name == "date");
}

#[tokio::test(flavor = "current_thread")]
async fn store_round_trip_and_node_actions() {
    let app = crate::test_support::test_app();
    let act = |name: &str, params: &[(&str, &str)]| ActionRequest::new(name, params);
    let links = format!("{}\nvless://{TEST_UUID}@a.example.com:443?type=h2&security=tls", fixture("trojan"));
    let steps = action(&app, &act("v2raya.import", &[("links", &links)])).await.unwrap();
    assert_eq!(steps.len(), 1);
    let c = ctx();
    run_steps(steps, &c).await.unwrap();
    let (store, _) = load(&app);
    assert_eq!(store.nodes.len(), 2);
    let good = store.nodes.iter().find(|n| n.unsupported.is_empty()).unwrap().clone();
    let bad = store.nodes.iter().find(|n| !n.unsupported.is_empty()).unwrap().clone();
    assert!(action(&app, &act("v2raya.node.select", &[("id", &bad.id)])).await.is_err(), "unsupported node must not be selectable");
    action(&app, &act("v2raya.node.select", &[("id", &good.id)])).await.unwrap();
    assert_eq!(load(&app).1.active, good.id, "active node not saved");
    action(&app, &act("v2raya.settings", &[("mode", "rules"), ("ownTraffic", "true"), ("rules", r#"[{"kind":"ip","values":"1.2.3.4","outbound":"direct"}]"#)])).await.unwrap();
    assert!(action(&app, &act("v2raya.settings", &[("mode", "rules"), ("rules", r#"[{"kind":"ip","values":"nope","outbound":"direct"}]"#)])).await.is_err(), "bad rule must be rejected");
    assert!(action(&app, &act("v2raya.node.native", &[("id", &good.id), ("enabled", "true")])).await.is_err(), "node already native must reject the toggle");
    assert!(action(&app, &act("v2raya.node.select", &[("id", "zz")])).await.is_err(), "bad id");
}

#[tokio::test(flavor = "current_thread")]
async fn action_validation_messages() {
    let app = crate::test_support::test_app();
    let err = |name: &str, params: &[(&str, &str)]| {
        let (app, request) = (app.clone(), ActionRequest::new(name, params));
        async move { action(&app, &request).await.err().unwrap_or_else(|| "<ok>".into()) }
    };
    assert_eq!(err("v2raya.import", &[]).await, "paste at least one share link");
    assert_eq!(err("v2raya.import", &[("links", "bogus\nnope://x")]).await, "no valid share links found: bogus: not a share link; nope://x: unknown scheme \"nope\"");
    assert_eq!(err("v2raya.sub.add", &[("url", "ftp://x")]).await, "subscription URL must be http, https or a sub:// link");
    assert_eq!(err("v2raya.sub.add", &[("url", "https://a.example/s"), ("name", &"n".repeat(61))]).await, "name is too long");
    assert_eq!(err("v2raya.sub.refresh", &[("id", "zz")]).await, "invalid subscription");
    assert_eq!(err("v2raya.sub.delete", &[("id", "abcd1234")]).await, "unknown subscription");
    assert_eq!(err("v2raya.settings", &[("mode", "other")]).await, "mode must be global or rules");
    assert_eq!(err("v2raya.settings", &[("mode", "global"), ("rules", "{}")]).await, "rules must be a JSON list of at most 100 entries");
    assert_eq!(err("v2raya.test", &[("ids", "abcd1234,zz")]).await, "invalid node id");
    assert_eq!(err("v2raya.node.delete", &[("id", "abcd1234")]).await, "unknown node");
    assert_eq!(err("v2raya.node.delete", &[("id", "no")]).await, "invalid node");
    assert_eq!(err("v2raya.start", &[]).await, "select a node first");
    assert_eq!(err("v2raya.nonsense", &[]).await, ERR_UNKNOWN_ACTION);
    assert_eq!(err("v2raya.setclock", &[("epoch", "x")]).await, "the browser clock value is out of range");
    let too_many = format!("[{}]", vec![r#"{"kind":"ip","values":"1.1.1.1","outbound":"direct"}"#; 101].join(","));
    assert_eq!(err("v2raya.settings", &[("mode", "global"), ("rules", &too_many)]).await, "rules must be a JSON list of at most 100 entries");
}

#[tokio::test(flavor = "current_thread")]
async fn subscription_add_delete_and_state_files() {
    let app = crate::test_support::test_app();
    let act = |name: &str, params: &[(&str, &str)]| ActionRequest::new(name, params);
    let steps = action(&app, &act("v2raya.sub.add", &[("url", "https://127.0.0.1:1/sub"), ("name", "  Mine ")])).await.unwrap();
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].name, "Fetch subscription");
    let (store, _) = load(&app);
    assert!(store.subs.len() == 1 && store.subs[0].name == "Mine" && store.subs[0].updated == StoreTime::default());
    let text = std::fs::read_to_string(app.state.join("v2raya/nodes.json")).unwrap();
    assert!(text.contains("\"nodes\": null") && text.contains("\"updated\": \"0001-01-01T00:00:00Z\"") && text.contains("\"count\": 0"), "{text}");
    assert_eq!(action(&app, &act("v2raya.sub.add", &[("url", "https://127.0.0.1:1/sub")])).await.err().unwrap(), "this subscription is already added");
    let id = store.subs[0].id.clone();
    assert!(action(&app, &act("v2raya.sub.delete", &[("id", &id)])).await.unwrap().is_empty());
    assert!(load(&app).0.subs.is_empty());
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(std::fs::metadata(app.state.join("v2raya/nodes.json")).unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(std::fs::metadata(app.state.join("v2raya")).unwrap().permissions().mode() & 0o777, 0o700);
}

fn page_action_names(src: &str) -> Vec<String> {
    // regexp `"(v2raya\.[a-z.]+)"`
    let mut names = Vec::new();
    let mut rest = src;
    while let Some(i) = rest.find("\"v2raya.") {
        let tail = &rest[i + 1 + "v2raya.".len()..];
        let end = tail.find(|c: char| !(c.is_ascii_lowercase() || c == '.')).unwrap_or(tail.len());
        if end > 0 && tail[end..].starts_with('"') {
            names.push(format!("v2raya.{}", &tail[..end]));
        }
        rest = &rest[i + 1..];
    }
    names
}

/// Every action the v2rayA page sends must reach a handler.
#[tokio::test(flavor = "current_thread")]
async fn page_actions_are_handled() {
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../frontend/src/pages/V2raya.tsx")).unwrap();
    let names = page_action_names(&src);
    assert!(names.len() >= 10, "found only {} action names", names.len());
    let app = crate::test_support::test_app();
    for name in &names {
        let res = action(&app, &ActionRequest::new(name, &[])).await;
        assert!(res.err().as_deref() != Some(ERR_UNKNOWN_ACTION), "{name} has no handler");
    }
    assert!(!src.contains("\"proxy.") || !src.split("\"proxy.").skip(1).any(|t| t.starts_with(|c: char| c.is_ascii_lowercase())), "page still sends an old proxy.* action");
}

// ---------------------------------------------------------------------------
// v2raya_e2e_test.go (device harness)
// ---------------------------------------------------------------------------

/// OPENSTICK_V2RAYA_E2E=file.json runs a list of actions
/// `{"action":..., "params":{...}}` against OPENSTICK_V2RAYA_STATE.
#[tokio::test(flavor = "current_thread")]
async fn e2e_actions() {
    let Ok(file) = std::env::var("OPENSTICK_V2RAYA_E2E") else { return };
    let list: Vec<ActionRequest> = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    let app = crate::app::App::with_parts(&std::env::var("OPENSTICK_V2RAYA_STATE").unwrap_or_default(), std::sync::Arc::new(|_, _| Box::pin(async { Ok(()) })), crate::http::Assets::from_files(vec![]));
    for req in list {
        let steps = action(&app, &req).await;
        eprintln!("== {}: validation={:?}", req.action, steps.as_ref().err());
        let steps = steps.unwrap();
        let c = JobCtx { cancel: Cancel::new(), out: Out::new(1 << 20) };
        let mut result = Ok(());
        for s in steps {
            result = match s.run {
                Some(f) => f(c.clone()).await,
                None => c.exec("", &s.name, &s.args.iter().map(String::as_str).collect::<Vec<_>>()).await,
            };
            if let Err(e) = &result {
                c.out.write_str(&format!("ERROR: {e}\n"));
                break;
            }
        }
        eprintln!("{} result err={:?}\n{}", req.action, result.err(), c.out.text());
    }
}

// ---------------------------------------------------------------------------
// Behaviour with a fake core
// ---------------------------------------------------------------------------

fn fake_core(app: &App, script_body: &str) {
    use std::os::unix::fs::PermissionsExt;
    let path = app.state.join("fake-core.sh");
    std::fs::write(&path, format!("#!/bin/sh\n{script_body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    CORE_OVERRIDE.with(|c| *c.borrow_mut() = Some(path.to_string_lossy().into_owned()));
}

#[tokio::test(flavor = "current_thread")]
async fn write_config_validates_before_swapping() {
    let app = crate::test_support::test_app();
    let n = must_node(&fixture("trojan"));
    let mut sub_nodes = vec![n.clone()];
    sub_nodes[0].sub = String::new();
    save_store(&app, &Store { nodes: sub_nodes, subs: vec![] }).unwrap();
    save_settings(&app, &Settings { active: n.id.clone(), mode: "global".into(), ..Default::default() }).unwrap();
    // The core is asked to test the candidate; this one accepts only the first config.
    fake_core(&app, "case \"$*\" in *-test*) test -f \"$(dirname \"$0\")/accept\" && exit 0; echo 'bad config line 1'; echo 'line 2' >&2; exit 1;; esac");
    let c = ctx();
    let err = write_config(&app, &c).await.unwrap_err();
    assert_eq!(err, "the core rejected the generated configuration, nothing was changed:\nbad config line 1\nline 2");
    assert!(!app.state.join("v2raya/config.json").exists() && !app.state.join("v2raya/config.candidate.json").exists());
    std::fs::write(app.state.join("accept"), "").unwrap();
    write_config(&app, &c).await.unwrap();
    assert_eq!(c.out.text(), "Configuration validated and written\n");
    let first = std::fs::read(app.state.join("v2raya/config.json")).unwrap();
    let cfg: Value = serde_json::from_slice(&first).unwrap();
    assert_eq!(cfg["inbounds"][0]["port"], 52345);
    assert!(!app.state.join("v2raya/config.json.bak").exists());
    write_config(&app, &c).await.unwrap();
    assert_eq!(std::fs::read(app.state.join("v2raya/config.json.bak")).unwrap(), first);
}

#[tokio::test(flavor = "current_thread")]
async fn node_edit_runs_core_test_and_persists() {
    let app = crate::test_support::test_app();
    let n = must_node(&fixture("trojan"));
    save_store(&app, &Store { nodes: vec![n.clone()], subs: vec![] }).unwrap();
    fake_core(&app, "case \"$*\" in *-test*) grep -q '\"tag\":\"proxy\"' \"$4\" || exit 3; grep -q BADPROTO \"$4\" && { echo 'unknown protocol'; exit 1; }; exit 0;; esac");
    let act = |outbound: &str| ActionRequest::new("v2raya.node.edit", &[("id", &n.id), ("outbound", outbound)]);
    assert_eq!(action(&app, &act("{")).await.err().unwrap(), "invalid JSON: unexpected end of JSON input");
    assert!(action(&app, &act("[1]")).await.err().unwrap().starts_with("invalid JSON: json: cannot unmarshal array into Go value of type map[string]interface {}"));
    assert_eq!(action(&app, &act("{}")).await.err().unwrap(), "the outbound needs a \"protocol\"");
    assert_eq!(action(&app, &act(r#"{"protocol":"BADPROTO"}"#)).await.err().unwrap(), "the core rejected this outbound:\nunknown protocol");
    assert!(!app.state.join("v2raya/config.edit.json").exists());
    let steps = action(&app, &act(r#"{"protocol":"vless","tag":"x","settings":{"a":1}}"#)).await.unwrap();
    assert!(steps.is_empty());
    let node = load(&app).0.nodes.remove(0);
    assert!(node.edited && node.protocol == "vless");
    assert_eq!(node.outbound.unwrap(), *json!({"protocol": "vless", "settings": {"a": 1}}).as_object().unwrap());
}

#[tokio::test(flavor = "current_thread")]
async fn latency_marks_results() {
    let app = crate::test_support::test_app();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port() as i64;
    tokio::spawn(async move {
        loop {
            let _ = listener.accept().await;
        }
    });
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let closed_port = closed.local_addr().unwrap().port() as i64;
    drop(closed);
    let mut up = node("aaaa1111", "");
    up.server = "127.0.0.1".into();
    up.port = port;
    let mut down = node("bbbb2222", "");
    down.server = "127.0.0.1".into();
    down.port = closed_port;
    let mut udp = node("cccc3333", "");
    udp.protocol = "hysteria2".into();
    let mut broken = node("dddd4444", "");
    broken.unsupported = "x".into();
    save_store(&app, &Store { nodes: vec![up, down, udp, broken], subs: vec![] }).unwrap();
    let steps = action(&app, &ActionRequest::new("v2raya.test", &[])).await.unwrap();
    let c = ctx();
    run_steps(steps, &c).await.unwrap();
    assert_eq!(c.out.text(), "1 of 2 nodes answered\n");
    let store = load(&app).0;
    let latency = |id: &str| store.find(id).unwrap().latency;
    assert!(latency("aaaa1111") >= 1);
    assert_eq!(latency("bbbb2222"), -1);
    assert_eq!(latency("cccc3333"), 0);
    // Only UDP nodes selected: nothing to test.
    let steps = action(&app, &ActionRequest::new("v2raya.test", &[("ids", "cccc3333")])).await.unwrap();
    assert_eq!(run_steps(steps, &c).await.unwrap_err(), "no TCP based nodes to test (Hysteria2, TUIC, Juicity and WireGuard use UDP)");
}

/// A tiny HTTP server: `routes` maps path to (status, headers, body).
type Route = (&'static str, u16, Vec<(&'static str, String)>, Vec<u8>);

async fn http_server(routes: Vec<Route>) -> u16 {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        loop {
            let Ok((mut s, _)) = listener.accept().await else { return };
            let routes = routes.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 8192];
                let n = s.read(&mut buf).await.unwrap_or(0);
                let head = String::from_utf8_lossy(&buf[..n]).into_owned();
                let path = head.split_whitespace().nth(1).unwrap_or("/").to_string();
                let agent = head.lines().find(|l| l.to_lowercase().starts_with("user-agent:")).unwrap_or("").to_string();
                let (status, headers, body) = match routes.iter().find(|r| r.0 == path) {
                    Some(r) => (r.1, r.2.clone(), r.3.clone()),
                    None => (404, vec![], b"nope".to_vec()),
                };
                let body = if path == "/agent" { agent.into_bytes() } else { body };
                let mut out = format!("HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n", body.len());
                for (k, v) in headers {
                    out.push_str(&format!("{k}: {v}\r\n"));
                }
                out.push_str("\r\n");
                let _ = s.write_all(out.as_bytes()).await;
                let _ = s.write_all(&body).await;
            });
        }
    });
    port
}

#[tokio::test(flavor = "current_thread")]
async fn http_client_follows_redirects_and_limits() {
    use std::io::Write;
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gz.write_all(b"zipped body").unwrap();
    let gz = gz.finish().unwrap();
    let port = http_server(vec![
        ("/ok", 200, vec![], b"hello".to_vec()),
        ("/agent", 200, vec![], vec![]),
        ("/redir", 302, vec![("Location", "/ok".into())], vec![]),
        ("/loop", 302, vec![("Location", "/loop".into())], vec![]),
        ("/gone", 302, vec![], vec![]),
        ("/gz", 200, vec![("Content-Encoding", "gzip".into())], gz),
        ("/big", 200, vec![], vec![b'x'; 100]),
        ("/err", 503, vec![], b"x".to_vec()),
    ])
    .await;
    let get = |path: &str, limit: u64| {
        let url = format!("http://127.0.0.1:{port}{path}");
        async move { fetch::get_limited(&Cancel::new(), fetch::Client::new(false), &url, limit, "UA/1").await }
    };
    assert_eq!(get("/ok", 100).await.unwrap(), b"hello");
    assert_eq!(get("/redir", 100).await.unwrap(), b"hello");
    assert_eq!(get("/gz", 100).await.unwrap(), b"zipped body");
    assert_eq!(String::from_utf8(get("/agent", 100).await.unwrap()).unwrap(), "user-agent: UA/1");
    assert_eq!(get("/big", 100).await.unwrap().len(), 100);
    assert_eq!(get("/big", 99).await.unwrap_err(), "download is larger than the allowed size");
    assert_eq!(get("/err", 100).await.unwrap_err(), "server answered HTTP 503");
    assert_eq!(get("/gone", 100).await.unwrap_err(), "server answered HTTP 302");
    assert!(get("/loop", 100).await.unwrap_err().contains("stopped after 10 redirects"));
    assert!(get("/missing", 100).await.unwrap_err().contains("404"));
}

#[tokio::test(flavor = "current_thread")]
async fn refresh_subscription_imports_and_records() {
    let app = crate::test_support::test_app();
    let body = format!("vless://{TEST_UUID}@a.example.com:443?security=tls#a\ntrojan://pw@b.example.com:443#b\nbogus://x\n");
    let port = http_server(vec![("/sub", 200, vec![], b64(&body).into_bytes()), ("/html", 200, vec![], b"<html>".to_vec())]).await;
    let act = |name: &str, params: &[(&str, &str)]| ActionRequest::new(name, params);
    let url = format!("http://127.0.0.1:{port}/sub");
    let steps = action(&app, &act("v2raya.sub.add", &[("url", &url)])).await.unwrap();
    let c = ctx();
    run_steps(steps, &c).await.unwrap();
    let text = c.out.text();
    assert!(text.starts_with("Fetching Subscription\nImported 2 nodes (0 cannot be used on this core)\n"), "{text}");
    assert!(text.contains("Skipped: bogus://x: unknown scheme \"bogus\"\n"), "{text}");
    let (store, _) = load(&app);
    assert!(store.nodes.len() == 2 && store.nodes.iter().all(|n| n.sub == store.subs[0].id));
    assert!(store.subs[0].count == 2 && store.subs[0].error.is_empty() && store.subs[0].updated != StoreTime::default());
    // A broken refresh records the error and keeps the nodes.
    let mut s = store.clone();
    s.subs[0].url = format!("http://127.0.0.1:{port}/html");
    save_store(&app, &s).unwrap();
    let steps = action(&app, &act("v2raya.sub.refresh", &[("id", &store.subs[0].id)])).await.unwrap();
    assert_eq!(run_steps(steps, &c).await.unwrap_err(), "no usable share links were found in the subscription");
    let (after, _) = load(&app);
    assert_eq!(after.subs[0].error, "no usable share links were found in the subscription");
    assert_eq!(after.nodes.len(), 2);
    let steps = action(&app, &act("v2raya.sub.refresh", &[("id", "abcd1234")])).await.unwrap();
    assert_eq!(run_steps(steps, &c).await.unwrap_err(), "unknown subscription");
}

#[tokio::test(flavor = "current_thread")]
async fn state_and_node_get_json() {
    let app = crate::test_support::test_app();
    save_store(&app, &Store { nodes: vec![must_node(&fixture("trojan")), must_node(&fixture("vless-fp"))], subs: vec![] }).unwrap();
    let resp = state(&app, Rq::test("GET", "/api/v2raya?logs=0", b"")).await;
    let body = http_body_util::BodyExt::collect(resp.into_body()).await.unwrap().to_bytes();
    let v: Value = serde_json::from_slice(&body).unwrap();
    assert!(v["subs"].is_null() && v["settings"]["rules"].is_null() && v["settings"]["mode"] == "rules");
    assert_eq!(v["logs"], "");
    assert!(v["nodes"].as_array().unwrap().iter().all(|n| n.get("outbound").is_none()));
    assert_eq!(v["nodes"][0]["name"], "a");
    assert_eq!(v["status"]["active"], false);
    assert_eq!(v["coreInstalled"], false);
    let mut keys: Vec<&String> = v.as_object().unwrap().keys().collect();
    keys.sort();
    assert_eq!(keys, ["clock", "coreInstalled", "geodata", "lan", "logs", "nodes", "openconnect", "settings", "status", "subs"]);
    let id = store_first_id(&app);
    let resp = node_get(&app, Rq::test("GET", &format!("/api/v2raya/node?id={id}"), b"")).await;
    assert_eq!(resp.status().as_u16(), 200);
    let resp = node_get(&app, Rq::test("GET", "/api/v2raya/node?id=nope", b"")).await;
    assert_eq!(resp.status().as_u16(), 404);
}

fn store_first_id(app: &App) -> String {
    load(app).0.nodes[0].id.clone()
}

// ---------------------------------------------------------------------------
// Comparisons with the Go implementation
// ---------------------------------------------------------------------------

fn golden() -> Value {
    serde_json::from_str(include_str!("../../tests/v2raya/golden.json")).unwrap()
}

fn opt_list<T: Serialize>(v: &[T]) -> Value {
    if v.is_empty() {
        Value::Null
    } else {
        serde_json::to_value(v).unwrap()
    }
}

#[test]
fn links_match_go_output() {
    let golden = golden();
    let corpus = std::fs::read_to_string(data_dir().join("corpus-links.txt")).unwrap();
    let lines: Vec<&str> = corpus.trim_end_matches('\n').split('\n').collect();
    let expected = golden["links"].as_array().unwrap();
    assert_eq!(lines.len(), expected.len());
    let mut failures = Vec::new();
    for (line, want) in lines.iter().zip(expected) {
        assert_eq!(want["input"], *line);
        let got = match parse_proxy_link(line) {
            Ok(n) => json!({"input": line, "node": n}),
            Err(e) => json!({"input": line, "err": e}),
        };
        if got != *want {
            failures.push(format!("{line}\n  go:   {want}\n  rust: {got}"));
        }
    }
    assert!(failures.is_empty(), "{} of {} links differ\n{}", failures.len(), lines.len(), failures.join("\n"));
}

#[test]
fn subscriptions_match_go_output() {
    let golden = golden();
    let expected = golden["subs"].as_object().unwrap();
    let mut seen = 0;
    let mut failures = Vec::new();
    for entry in std::fs::read_dir(data_dir().join("subs")).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let want = &expected[&name];
        let body = std::fs::read(&path).unwrap();
        let got = match parse_subscription(&body) {
            Ok((nodes, problems)) => json!({"nodes": opt_list(&nodes), "problems": opt_list(&problems)}),
            Err((problems, err)) => json!({"nodes": null, "problems": opt_list(&problems), "err": err}),
        };
        seen += 1;
        // yaml.v3 appends the line and the YAML type to shape errors; those details are not reproduced.
        let cut = |v: &Value| {
            let mut v = v.clone();
            if let Some(e) = v.get("err").and_then(Value::as_str).and_then(|e| e.split_once("yaml: unmarshal errors:")).map(|(a, _)| format!("{a}yaml: unmarshal errors:")) {
                v["err"] = json!(e);
            }
            v
        };
        if cut(&got) != cut(want) {
            failures.push(format!("{name}\n  go:   {want}\n  rust: {got}"));
        }
    }
    assert_eq!(seen, expected.len());
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn configs_match_go_output() {
    #[derive(Deserialize)]
    struct Case {
        name: String,
        link: String,
        #[serde(default, rename = "nativeTLS")]
        native_tls: bool,
        settings: Settings,
        #[serde(default)]
        geo: bool,
        #[serde(default, rename = "directDNS")]
        direct_dns: Vec<String>,
    }
    let cases: Vec<Case> = serde_json::from_slice(&std::fs::read(data_dir().join("config-cases.json")).unwrap()).unwrap();
    let golden = golden();
    let expected = golden["configs"].as_object().unwrap();
    assert_eq!(cases.len(), expected.len());
    let mut failures = Vec::new();
    for c in cases {
        let mut n = must_node(&c.link);
        n.native_tls = c.native_tls;
        let got = match build_proxy_config(&c.settings, Some(&n), &BuildOptions { geo: c.geo, direct_dns: c.direct_dns }) {
            Ok(cfg) => json!({"config": cfg}),
            Err(e) => json!({"err": e}),
        };
        if got != expected[&c.name] {
            failures.push(format!("{}\n  go:   {}\n  rust: {got}", c.name, expected[&c.name]));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn subscription_urls_match_go_output() {
    let golden = golden();
    let urls: Vec<String> = serde_json::from_slice(&std::fs::read(data_dir().join("sub-urls.json")).unwrap()).unwrap();
    let expected = golden["urls"].as_array().unwrap();
    let mut failures = Vec::new();
    for (url, want) in urls.iter().zip(expected) {
        let got = match normalize_subscription_url(url) {
            Ok(o) => json!({"input": url, "out": o}),
            Err(e) => json!({"input": url, "out": "", "err": e}),
        };
        if got != *want {
            failures.push(format!("{url:?}\n  go:   {want}\n  rust: {got}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn nft_scripts_match_go_output() {
    #[derive(Deserialize)]
    struct Case {
        lan: Vec<String>,
        own: bool,
        cgroup: String,
    }
    let cases: Vec<Case> = serde_json::from_slice(&std::fs::read(data_dir().join("nft-cases.json")).unwrap()).unwrap();
    let golden = golden();
    let expected = golden["nft"].as_array().unwrap();
    assert_eq!(cases.len(), expected.len());
    for (c, want) in cases.iter().zip(expected) {
        assert_eq!(nft_script(&c.lan, c.own, &c.cgroup), want.as_str().unwrap());
    }
}

/// Files written by the Go build load unchanged and are rewritten byte for byte.
#[test]
fn state_files_round_trip_byte_for_byte_with_go() {
    let src = data_dir().join("reference-state/v2raya");
    let app = crate::test_support::test_app();
    std::fs::create_dir_all(app.state.join("v2raya")).unwrap();
    for f in ["nodes.json", "settings.json"] {
        std::fs::copy(src.join(f), app.state.join("v2raya").join(f)).unwrap();
    }
    let (store, settings) = load(&app);
    assert!(store.nodes.len() == 12 && store.subs.len() == 3 && settings.rules.as_ref().unwrap().len() == 2 && settings.own_traffic);
    save_store(&app, &store).unwrap();
    save_settings(&app, &settings).unwrap();
    for f in ["nodes.json", "settings.json"] {
        assert_eq!(std::fs::read_to_string(app.state.join("v2raya").join(f)).unwrap(), std::fs::read_to_string(src.join(f)).unwrap(), "{f}");
    }
}
