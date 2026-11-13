//! WireGuard tunnels and the console managed nftables table (vpn_firewall.go).

use crate::actions::{valid_interface, ActionRequest, Plan, ERR_UNKNOWN_ACTION};
use crate::app::App;
use crate::exec::{command, output, run, Cancel, Step};
use crate::http::{fail, respond, Resp, Rq};
use crate::util::{atomic_write, join_path, path_err};
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

pub async fn wireguard_action(request: &ActionRequest) -> Plan {
    let name = request.p("name");
    if !valid_interface(name) || name.starts_with('-') {
        return Err("tunnel name must be 1\u{2013}15 letters, digits, dots, underscores or hyphens".into());
    }
    let path = join_path(&["/etc/wireguard", &format!("{name}.conf")]);
    match request.action.as_str() {
        "wireguard.save" => {
            let config = request.p("config");
            if !config.contains("[Interface]") {
                return Err("configuration needs an [Interface] section".into());
            }
            std::fs::DirBuilder::new().recursive(true).mode_compat(0o700).create("/etc/wireguard").map_err(|e| path_err("mkdir", "/etc/wireguard", &e))?;
            if let Ok(old) = std::fs::read(&path) {
                atomic_write(format!("{path}.bak"), &old, 0o600).map_err(|e| e.to_string())?;
            }
            atomic_write(&path, format!("{config}\n").as_bytes(), 0o600).map_err(|e| e.to_string())?;
            Ok(vec![])
        }
        "wireguard.up" | "wireguard.down" => {
            std::fs::metadata(&path).map_err(|e| path_err("stat", &path, &e))?;
            Ok(vec![Step::cmd("wg-quick", &[request.action.trim_start_matches("wireguard."), name])])
        }
        "wireguard.enable" | "wireguard.disable" => Ok(vec![Step::cmd("systemctl", &[request.action.trim_start_matches("wireguard."), &format!("wg-quick@{name}.service")])]),
        "wireguard.delete" => {
            if std::fs::metadata(format!("/sys/class/net/{name}")).is_ok() {
                return Err("stop the tunnel before deleting it".into());
            }
            if output("systemctl", &["is-enabled", &format!("wg-quick@{name}.service")]).await == "enabled" {
                return Err("disable tunnel autostart before deleting it".into());
            }
            std::fs::remove_file(&path).map_err(|e| path_err("remove", &path, &e))?;
            Ok(vec![])
        }
        _ => Err(ERR_UNKNOWN_ACTION.into()),
    }
}

trait DirModeCompat {
    fn mode_compat(&mut self, mode: u32) -> &mut Self;
}
impl DirModeCompat for std::fs::DirBuilder {
    fn mode_compat(&mut self, mode: u32) -> &mut Self {
        std::os::unix::fs::DirBuilderExt::mode(self, mode)
    }
}

pub async fn wireguard_keys(_app: &Arc<App>, _rq: Rq) -> Resp {
    let (private, res) = run("wg", &["genkey"]).await;
    if res.is_err() {
        return fail(500, &private);
    }
    let (public, res) = command(&Cancel::new(), Some(Duration::from_secs(5)), &private, "wg", &["pubkey"]).await;
    if res.is_err() {
        return fail(500, &public);
    }
    respond(&json!({"private": private.trim(), "public": public.trim()}))
}

pub const DEFAULT_FIREWALL: &str = "# Only this table is managed by the console. NetworkManager's NAT is untouched.
# Do not remove management access unless you have a recovery connection.
destroy table inet openstick_webui
table inet openstick_webui {
    chain input {
        type filter hook input priority -10; policy accept;
        iifname \"lo\" accept
        ct state established,related accept
        # Example: tcp dport 80 drop
    }
    chain forward {
        type filter hook forward priority -10; policy accept;
    }
}
";

pub async fn firewall_action(app: &Arc<App>, request: &ActionRequest) -> Plan {
    let path = app.state.join("firewall.nft");
    let path_s = path.to_string_lossy().into_owned();
    let bak = format!("{path_s}.bak");
    match request.action.as_str() {
        "firewall.save" => {
            let config = request.p("config");
            if config.is_empty() || config.len() > 65536 {
                return Err("ruleset must be 1\u{2013}65536 bytes".into());
            }
            // Restrict persistent rules to a dedicated table. Advanced global changes
            // remain available in the root terminal and /etc/nftables.conf editor.
            validate_firewall_scope(config)?;
            let candidate = app.state.join("firewall.candidate.nft");
            atomic_write(&candidate, config.as_bytes(), 0o600).map_err(|e| e.to_string())?;
            let (out, res) = run("nft", &["-c", "-f", &candidate.to_string_lossy()]).await;
            let _ = std::fs::remove_file(&candidate);
            if res.is_err() {
                return Err(format!("nftables validation failed: {out}"));
            }
            match std::fs::read(&path) {
                Ok(previous) => atomic_write(&bak, &previous, 0o600).map_err(|e| e.to_string())?,
                Err(_) => atomic_write(&bak, DEFAULT_FIREWALL.as_bytes(), 0o600).map_err(|e| e.to_string())?,
            }
            atomic_write(&path, config.as_bytes(), 0o600).map_err(|e| e.to_string())?;
            Ok(vec![Step::cmd("nft", &["-f", &path_s])])
        }
        "firewall.reset" => {
            atomic_write(&path, DEFAULT_FIREWALL.as_bytes(), 0o600).map_err(|e| e.to_string())?;
            Ok(vec![Step::cmd("nft", &["-f", &path_s])])
        }
        "firewall.rollback" => {
            let data = std::fs::read(&bak).map_err(|e| path_err("open", &bak, &e))?;
            atomic_write(&path, &data, 0o600).map_err(|e| e.to_string())?;
            Ok(vec![Step::cmd("nft", &["-f", &path_s])])
        }
        _ => Err(ERR_UNKNOWN_ACTION.into()),
    }
}

/// Parses top-level declarations rather than trusting a substring check. Rules
/// may contain arbitrary statements inside the single permitted table, not
/// includes, shell commands, other tables, or a global flush. nft validates syntax.
pub fn validate_firewall_scope(config: &str) -> Result<(), String> {
    let mut depth: i64 = 0;
    let mut top = String::new();
    for line in config.split('\n') {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if depth == 0 {
            if line == "destroy table inet openstick_webui" || line == "delete table inet openstick_webui" {
                continue;
            }
            if !line.starts_with("table inet openstick_webui {") {
                return Err("only the 'inet openstick_webui' table may be managed here; use the terminal for global rules".into());
            }
            top.push_str("table");
        }
        depth += line.matches('{').count() as i64 - line.matches('}').count() as i64;
        if depth < 0 {
            return Err("unbalanced firewall braces".into());
        }
        // Reject extra commands trailing a top-level closing brace.
        if depth == 0 && !line.ends_with('}') {
            return Err("unexpected top-level firewall command".into());
        }
    }
    if depth != 0 || top != "table" {
        return Err("provide exactly one complete inet openstick_webui table".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn firewall_scope() {
        validate_firewall_scope(DEFAULT_FIREWALL).unwrap();
        for config in ["flush ruleset", "include \"/etc/nftables.conf\"", "table inet another {\n}\n", "destroy table inet openstick_webui\n", &format!("{DEFAULT_FIREWALL}flush ruleset\n"), "table inet openstick_webui {\n"] {
            assert!(validate_firewall_scope(config).is_err(), "accepted unsafe configuration: {config}");
        }
    }
}
