//! `POST /api/action`: the explicit registry of privileged operations
//! (actions.go). Form values become executable arguments, never shell text.
//!
//! Extension point for later modules: add an arm to `plan` below (the
//! `openconnect.` and `v2raya.` prefixes already dispatch to stubs).

use crate::app::App;
use crate::exec::Step;
use crate::http::{fail, respond, Resp, Rq};
use crate::util::{all_bytes, is_alnum, is_digit, shape};
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Deserialize, Default, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct ActionRequest {
    #[serde(default, alias = "Action")]
    pub action: String,
    #[serde(default, alias = "Params")]
    pub params: Option<HashMap<String, String>>,
    #[serde(default, alias = "Confirm")]
    pub confirm: bool,
}

impl ActionRequest {
    #[allow(dead_code)] // constructor for tests and internal callers
    pub fn new(action: &str, params: &[(&str, &str)]) -> ActionRequest {
        ActionRequest { action: action.into(), params: Some(params.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()), confirm: false }
    }
    /// `request.Params[key]` (empty string when missing).
    pub fn p(&self, key: &str) -> &str {
        self.params.as_ref().and_then(|m| m.get(key)).map(String::as_str).unwrap_or("")
    }
    pub fn param_count(&self) -> usize {
        self.params.as_ref().map(|m| m.len()).unwrap_or(0)
    }
}

pub type Plan = Result<Vec<Step>, String>;

pub const ERR_UNKNOWN_ACTION: &str = "unknown or unsupported action";

pub fn valid_uuid(v: &str) -> bool {
    let parts: Vec<&str> = v.split('-').collect();
    let lens = [8, 4, 4, 4, 12];
    parts.len() == 5 && parts.iter().zip(lens).all(|(p, l)| p.len() == l && p.bytes().all(|c| c.is_ascii_hexdigit()))
}

pub fn valid_unit(v: &str) -> bool {
    let Some(prefix) = v.strip_suffix(".service") else { return false };
    all_bytes(prefix, 1, 160, |c| is_alnum(c) || b"_@.\\:-".contains(&c)) && !v.starts_with('-')
}

pub fn valid_interface(v: &str) -> bool {
    all_bytes(v, 1, 15, |c| is_alnum(c) || b"_.-".contains(&c)) && !v.starts_with('-') && v != "." && v != ".."
}

pub fn valid_package(v: &str) -> bool {
    shape(v, 1, 101, |c| c.is_ascii_lowercase() || is_digit(c), |c| c.is_ascii_lowercase() || is_digit(c) || b"+.:-".contains(&c))
}

pub fn numeric_id(v: &str) -> bool {
    all_bytes(v, 1, 8, is_digit)
}

pub fn valid_hostname(v: &str) -> bool {
    shape(v, 1, 63, is_alnum, |c| is_alnum(c) || c == b'.' || c == b'-')
}

pub fn valid_diag_host(v: &str) -> bool {
    shape(v, 1, 253, is_alnum, |c| is_alnum(c) || b".:%_-".contains(&c))
}

/// Chooses the module that plans an action.
async fn plan(app: &Arc<App>, rq: &Rq, request: &ActionRequest) -> Plan {
    let a = request.action.as_str();
    if a.starts_with("profile.") || a.starts_with("wifi.") || a.starts_with("route.") || a == "forwarding" {
        crate::network_actions::network_action(request)
    } else if a.starts_with("modem.") || a.starts_with("sim.") || a.starts_with("sms.") {
        crate::modem_actions::modem_action(request)
    } else if a.starts_with("wireguard.") {
        crate::vpn_firewall::wireguard_action(request).await
    } else if a.starts_with("openconnect.") {
        crate::openconnect::action(app, request).await
    } else if a.starts_with("v2raya.") {
        crate::v2raya::action(app, request).await
    } else if a.starts_with("ttl.") {
        crate::ttl::ttl_action(app, request)
    } else if a.starts_with("firewall.") {
        crate::vpn_firewall::firewall_action(app, request).await
    } else if a.starts_with("user.") {
        let actor = rq.session.as_ref().map(|s| s.username.clone()).unwrap_or_default();
        crate::users::user_action(app, request, &actor)
    } else if a.starts_with("hardware.") {
        crate::hardware::hardware_action(request)
    } else if a == "speedtest.run" {
        let app = app.clone();
        Ok(vec![Step::func("Device internet speed test", move |ctx| async move { crate::speedtest::run_speedtest(&app, ctx).await })])
    } else {
        crate::system_actions::system_action(app, request).await
    }
}

pub async fn action(app: &Arc<App>, mut rq: Rq) -> Resp {
    let request: ActionRequest = match rq.decode(crate::http::MAX_API_BODY).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    if let Some(params) = &request.params {
        for (key, value) in params {
            if value.len() > 65536 || value.contains('\0') {
                return fail(400, &format!("Invalid value for {key}"));
            }
        }
    }
    // Read-only diagnostics still use POST so they cannot be triggered cross-site.
    let read_only = request.action == "diagnostic" || request.action == "wifi.scan";
    if !read_only && !request.confirm {
        return fail(400, "Explicit confirmation is required for this change");
    }
    let steps = match plan(app, &rq, &request).await {
        Ok(s) => s,
        Err(e) => {
            app.audit(&request.action, "validation rejected", false);
            return fail(400, &e);
        }
    };
    if steps.is_empty() {
        app.audit(&request.action, "configuration saved", true);
        return respond(&json!({"ok": true, "message": "Configuration saved"}));
    }
    match app.start_job(&request.action, steps) {
        Ok(id) => respond(&json!({ "job": id })),
        Err(e) => fail(429, &e),
    }
}

/// Sets the device clock from a browser supplied Unix time. The stick has no
/// RTC, so after a reboot without LTE the clock can be far off. Bounds
/// (2024-01-01 .. 2100-01-01) keep a garbled value out of the clock.
#[allow(dead_code)] // used by the phase 2 openconnect and v2raya modules
pub fn set_clock_steps(value: &str) -> Plan {
    match value.parse::<i64>() {
        Ok(epoch) if (1704067200..=4102444800).contains(&epoch) => Ok(vec![Step::cmd("date", &["-u", "-s", &format!("@{value}")])]),
        _ => Err("the browser clock value is out of range".into()),
    }
}
