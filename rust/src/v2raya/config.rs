//! Core configuration generation and routing rules (v2raya_config.go).

use super::links::{go_quote, Node};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{json, Map, Value};
use std::net::IpAddr;

pub const PORT: i64 = 52345; // dokodemo-door TPROXY inbound (TCP and UDP, also carries DNS)
pub const SOCKS_PORT: i64 = 10808; // loopback only, used for the geodata download
pub const MARK: i64 = 255; // socket mark of every outbound socket of the core
pub const FWMARK: i64 = 1; // packets steered to the local TPROXY socket
pub const TABLE: i64 = 100;
pub const RULE_PRIO: i64 = 10;
pub const TABLE_NAME: &str = "openstick_v2raya";

/// Destinations that are never sent through the proxy. They are excluded in
/// nftables and again in the core routing.
pub const BYPASS_CIDRS: &[&str] = &["0.0.0.0/8", "10.0.0.0/8", "100.64.0.0/10", "127.0.0.0/8", "169.254.0.0/16", "172.16.0.0/12", "192.0.0.0/24", "192.168.0.0/16", "198.18.0.0/15", "224.0.0.0/4", "240.0.0.0/4"];

fn null_string<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(Option::<String>::deserialize(d)?.unwrap_or_default())
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Rule {
    /// domain or ip
    #[serde(default, deserialize_with = "null_string")]
    pub kind: String,
    /// Whitespace or comma separated.
    #[serde(default, deserialize_with = "null_string")]
    pub values: String,
    /// direct, proxy or block.
    #[serde(default, deserialize_with = "null_string")]
    pub outbound: String,
}

fn rules_or_null<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Vec<Rule>>, D::Error> {
    let raw = Option::<Vec<Option<Rule>>>::deserialize(d)?;
    Ok(raw.map(|v| v.into_iter().map(Option::unwrap_or_default).collect()))
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default, deserialize_with = "null_string")]
    pub active: String,
    /// global or rules
    #[serde(default = "default_mode", deserialize_with = "null_string")]
    pub mode: String,
    #[serde(default, rename = "ownTraffic")]
    pub own_traffic: bool,
    /// `null` until the user saves rules once, like Go's nil slice.
    #[serde(default, deserialize_with = "rules_or_null")]
    pub rules: Option<Vec<Rule>>,
}

fn default_mode() -> String {
    "rules".into()
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { active: String::new(), mode: default_mode(), own_traffic: false, rules: None }
    }
}

#[derive(Default)]
pub struct BuildOptions {
    /// geoip.dat and geosite.dat are available.
    pub geo: bool,
    /// Resolvers used for names that must resolve locally.
    pub direct_dns: Vec<String>,
}

const DOMAIN_PREFIXES: &[&str] = &["domain:", "full:", "keyword:", "regexp:", "geosite:", "ext:"];

fn domain_value_ok(v: &str) -> bool {
    !v.is_empty() && v.len() <= 253 && v.bytes().all(|c| c.is_ascii_alphanumeric() || b"._*+-:\\^$?|()[]/,@".contains(&c))
}

fn rule_values(raw: &str) -> Vec<&str> {
    raw.split([',', ' ', '\n', '\r', '\t', ';']).filter(|s| !s.is_empty()).collect()
}

/// `net.ParseCIDR` acceptance (address and a decimal prefix length in range).
fn valid_cidr(v: &str) -> bool {
    let Some((ip, bits)) = v.split_once('/') else { return false };
    let Ok(addr) = ip.parse::<IpAddr>() else { return false };
    if bits.is_empty() || bits.len() > 3 || !bits.bytes().all(|c| c.is_ascii_digit()) || (bits.len() > 1 && bits.starts_with('0')) {
        return false;
    }
    let n: u32 = bits.parse().unwrap_or(999);
    n <= if addr.is_ipv4() { 32 } else { 128 }
}

/// Validates one rule and returns the Xray matcher strings.
pub fn normalize_rule(r: &Rule, geo: bool) -> Result<Vec<String>, String> {
    if !matches!(r.outbound.as_str(), "direct" | "proxy" | "block") {
        return Err("rule outbound must be direct, proxy or block".into());
    }
    let mut out = Vec::new();
    for v in rule_values(&r.values) {
        match r.kind.as_str() {
            "domain" => {
                if !domain_value_ok(v) {
                    return Err(format!("invalid domain entry {}", go_quote(v)));
                }
                let mut known = false;
                for p in DOMAIN_PREFIXES {
                    if v.starts_with(p) {
                        known = true;
                        if (*p == "geosite:" || *p == "ext:") && !geo {
                            return Err(format!("{} needs geosite.dat, download the geodata files first", go_quote(v)));
                        }
                    }
                }
                if known {
                    out.push(v.to_string());
                } else {
                    out.push(format!("domain:{}", v.strip_prefix("*.").unwrap_or(v)));
                }
            }
            "ip" => {
                if v.starts_with("geoip:") {
                    if !geo {
                        return Err(format!("{} needs geoip.dat, download the geodata files first", go_quote(v)));
                    }
                } else if v.parse::<IpAddr>().is_err() && !valid_cidr(v) {
                    return Err(format!("invalid IP or CIDR {}", go_quote(v)));
                }
                out.push(v.to_string());
            }
            _ => return Err("rule kind must be domain or ip".into()),
        }
    }
    if out.is_empty() {
        return Err("a rule has no entries".into());
    }
    Ok(out)
}

/// Tags the outbound and marks its sockets so the nftables rules never
/// capture the core's own traffic.
fn finish_outbound(n: &Node) -> Value {
    let mut ob = n.outbound.clone().unwrap_or_default();
    ob.insert("tag".into(), json!("proxy"));
    let mut stream = match ob.remove("streamSettings") {
        Some(Value::Object(m)) => m,
        _ => Map::new(),
    };
    stream.insert("sockopt".into(), json!({"mark": MARK, "domainStrategy": "UseIPv4"}));
    if n.native_tls {
        if let Some(Value::Object(tls)) = stream.get_mut("tlsSettings") {
            tls.insert("fingerprint".into(), json!("unsafe"));
        }
    }
    ob.insert("streamSettings".into(), Value::Object(stream));
    Value::Object(ob)
}

pub fn build_proxy_config(s: &Settings, n: Option<&Node>, opt: &BuildOptions) -> Result<Value, String> {
    let n = n.ok_or("select a node first")?;
    if !n.unsupported.is_empty() {
        return Err(format!("this node cannot be used: {}", n.unsupported));
    }
    let mut direct_domains: Vec<String> = vec![];
    if n.server.parse::<IpAddr>().is_err() {
        direct_domains.push(format!("full:{}", n.server));
    }
    let mut routing: Vec<Value> = vec![
        json!({"inboundTag": ["tproxy-in"], "port": "53", "outboundTag": "dns-out"}),
        json!({"inboundTag": ["dns-direct"], "outboundTag": "direct"}),
        json!({"ip": BYPASS_CIDRS, "outboundTag": "direct"}),
    ];
    if s.mode == "rules" {
        for r in s.rules.iter().flatten() {
            let values = normalize_rule(r, opt.geo)?;
            let mut rule = Map::new();
            rule.insert("outboundTag".into(), json!(r.outbound));
            if r.kind == "domain" {
                if r.outbound == "direct" {
                    for v in &values {
                        if !v.starts_with("geosite:") && !v.starts_with("ext:") && !v.starts_with("regexp:") {
                            direct_domains.push(v.clone());
                        }
                    }
                }
                rule.insert("domain".into(), json!(values));
            } else {
                rule.insert("ip".into(), json!(values));
            }
            routing.push(Value::Object(rule));
        }
    }
    let resolvers: Vec<String> = if opt.direct_dns.is_empty() { vec!["1.1.1.1".into(), "8.8.8.8".into()] } else { opt.direct_dns.clone() };
    let mut dns_servers: Vec<Value> = vec![];
    if !direct_domains.is_empty() {
        for r in &resolvers {
            dns_servers.push(json!({"address": r, "port": 53, "domains": direct_domains, "tag": "dns-direct", "skipFallback": true}));
        }
    }
    dns_servers.push(json!({"address": "tcp://1.1.1.1"}));
    dns_servers.push(json!({"address": "tcp://8.8.8.8"}));
    let mark = json!({"sockopt": {"mark": MARK, "domainStrategy": "UseIPv4"}});
    let sniff = json!({"enabled": true, "destOverride": ["http", "tls", "quic"], "routeOnly": true});
    Ok(json!({
        "log": {"loglevel": "warning"},
        "dns": {"servers": dns_servers, "queryStrategy": "UseIPv4"},
        "inbounds": [
            {"tag": "tproxy-in", "port": PORT, "protocol": "dokodemo-door",
             "settings": {"network": "tcp,udp", "followRedirect": true},
             "streamSettings": {"sockopt": {"tproxy": "tproxy", "mark": MARK}},
             "sniffing": sniff},
            {"tag": "socks-in", "listen": "127.0.0.1", "port": SOCKS_PORT, "protocol": "socks",
             "settings": {"udp": true}, "sniffing": {"enabled": true, "destOverride": ["http", "tls"], "routeOnly": true}},
        ],
        "outbounds": [
            finish_outbound(n),
            {"tag": "direct", "protocol": "freedom", "streamSettings": mark},
            {"tag": "block", "protocol": "blackhole"},
            {"tag": "dns-out", "protocol": "dns", "settings": {"rules": [
                {"qtype": "1,28", "action": "hijack"},
                {"action": "return"},
            ]}},
        ],
        "routing": {"domainStrategy": "AsIs", "rules": routing},
    }))
}
