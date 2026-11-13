//! Outgoing TTL rewrite on the mobile uplink (ttl.go).
//!
//! It lives in its own nftables table so the custom firewall table and this
//! setting never overwrite each other. The postrouting hook runs after
//! forwarding has decremented the TTL, so the stick and every client leave
//! with the same value.

use crate::actions::{ActionRequest, Plan, ERR_UNKNOWN_ACTION};
use crate::app::App;
use crate::exec::{command, run, Cancel, Step};
use crate::util::atomic_write;
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TtlConfig {
    pub enabled: bool,
    pub ttl: i64,
    pub ipv6: bool,
}

impl Default for TtlConfig {
    fn default() -> TtlConfig {
        TtlConfig { enabled: false, ttl: 64, ipv6: true }
    }
}

pub fn ttl_ruleset(c: &TtlConfig) -> String {
    let mut rules = String::new();
    if c.enabled {
        rules.push_str(&format!("\t\toifname \"wwan*\" ip ttl set {}\n", c.ttl));
        if c.ipv6 {
            rules.push_str(&format!("\t\toifname \"wwan*\" ip6 hoplimit set {}\n", c.ttl));
        }
    }
    // "add table" then "delete table" makes loading idempotent and drops old rules.
    format!("add table inet openstick_ttl\ndelete table inet openstick_ttl\ntable inet openstick_ttl {{\n\tchain postrouting {{\n\t\ttype filter hook postrouting priority mangle; policy accept;\n{rules}\t}}\n}}\n")
}

pub fn ttl_load(app: &App) -> TtlConfig {
    std::fs::read(app.state.join("ttl.json")).ok().and_then(|data| serde_json::from_slice(&data).ok()).unwrap_or_default()
}

pub fn ttl_action(app: &App, request: &ActionRequest) -> Plan {
    if request.action != "ttl.save" {
        return Err(ERR_UNKNOWN_ACTION.into());
    }
    let ttl = match request.p("ttl").parse::<i64>() {
        Ok(n) if (1..=255).contains(&n) => n,
        _ => return Err("TTL must be a whole number from 1 to 255".into()),
    };
    let c = TtlConfig { enabled: request.p("enabled") == "true", ttl, ipv6: request.p("ipv6") == "true" };
    let data = serde_json::to_string_pretty(&c).map_err(|e| e.to_string())?;
    atomic_write(app.state.join("ttl.json"), data.as_bytes(), 0o600).map_err(|e| e.to_string())?;
    let path = app.state.join("ttl.nft");
    atomic_write(&path, ttl_ruleset(&c).as_bytes(), 0o600).map_err(|e| e.to_string())?;
    Ok(vec![Step::cmd_owned("nft", vec!["-f".into(), path.to_string_lossy().into_owned()])])
}

/// `ip ttl set [0-9]+` anywhere in the text.
fn has_ttl_rule(text: &str) -> bool {
    text.match_indices("ip ttl set ").any(|(i, m)| text[i + m.len()..].starts_with(|c: char| c.is_ascii_digit()))
}

/// Reports whether the kernel currently has the rewrite rule loaded.
pub async fn ttl_active() -> bool {
    let (out, res) = run("nft", &["list", "table", "inet", "openstick_ttl"]).await;
    res.is_ok() && has_ttl_rule(&out)
}

pub async fn restore_ttl(app: &App) {
    let path = app.state.join("ttl.nft");
    if std::fs::metadata(&path).is_err() {
        return;
    }
    let (out, res) = command(&Cancel::new(), Some(Duration::from_secs(10)), "", "nft", &["-f", &path.to_string_lossy()]).await;
    app.audit("ttl.boot", &out, res.is_ok());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ttl_render() {
        let rules = ttl_ruleset(&TtlConfig { enabled: true, ttl: 65, ipv6: true });
        for want in ["table inet openstick_ttl", "hook postrouting priority mangle", r#"oifname "wwan*" ip ttl set 65"#, r#"oifname "wwan*" ip6 hoplimit set 65"#] {
            assert!(rules.contains(want), "missing {want:?} in\n{rules}");
        }
        assert!(!ttl_ruleset(&TtlConfig { enabled: true, ttl: 64, ipv6: false }).contains("hoplimit"), "IPv6 off must not set the hop limit");
        // Disabled still declares the table so that loading it replaces old rules.
        let off = ttl_ruleset(&TtlConfig { enabled: false, ttl: 0, ipv6: false });
        assert!(off.contains("table inet openstick_ttl") && !off.contains("ttl set"), "disabled ruleset:\n{off}");
    }

    #[test]
    fn ttl_ruleset_text_matches_go() {
        assert_eq!(
            ttl_ruleset(&TtlConfig { enabled: true, ttl: 65, ipv6: true }),
            "add table inet openstick_ttl\ndelete table inet openstick_ttl\ntable inet openstick_ttl {\n\tchain postrouting {\n\t\ttype filter hook postrouting priority mangle; policy accept;\n\t\toifname \"wwan*\" ip ttl set 65\n\t\toifname \"wwan*\" ip6 hoplimit set 65\n\t}\n}\n"
        );
        assert!(has_ttl_rule("oifname \"wwan*\" ip ttl set 65") && !has_ttl_rule("ip ttl set x") && !has_ttl_rule("ip ttl set "));
    }

    #[test]
    fn ttl_save_action() {
        let app = crate::test_support::test_app();
        for bad in [[("enabled", "true"), ("ttl", "0")], [("enabled", "true"), ("ttl", "256")], [("enabled", "true"), ("ttl", "6a")]] {
            assert!(ttl_action(&app, &ActionRequest::new("ttl.save", &bad)).is_err(), "accepted {bad:?}");
        }
        assert_eq!(ttl_action(&app, &ActionRequest::new("ttl.save", &[("enabled", "true"), ("ttl", "0")])).err().unwrap(), "TTL must be a whole number from 1 to 255");
        assert!(ttl_action(&app, &ActionRequest::new("ttl.other", &[])).is_err());
        let steps = ttl_action(&app, &ActionRequest::new("ttl.save", &[("enabled", "true"), ("ttl", "65"), ("ipv6", "true")])).unwrap();
        assert_eq!(steps.len(), 1);
        assert_eq!(steps[0].name, "nft");
        assert_eq!(ttl_load(&app), TtlConfig { enabled: true, ttl: 65, ipv6: true });
        let rules = std::fs::read_to_string(app.state.join("ttl.nft")).unwrap();
        assert!(rules.contains("ip ttl set 65"), "rules file:\n{rules}");
        let json = std::fs::read_to_string(app.state.join("ttl.json")).unwrap();
        assert_eq!(json, "{\n  \"enabled\": true,\n  \"ttl\": 65,\n  \"ipv6\": true\n}");
    }

    #[test]
    fn ttl_load_defaults() {
        let app = crate::test_support::test_app();
        assert_eq!(ttl_load(&app), TtlConfig { enabled: false, ttl: 64, ipv6: true });
    }
}
