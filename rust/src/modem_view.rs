//! Flattened ModemManager views for the cellular page (modem_view.go).

use crate::actions::numeric_id;
use crate::exec::run;
use crate::monitor::{as_list, nested, string_value};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// mmcli prints "--" for any property it has no value for.
pub fn mm_value(v: &Value) -> String {
    let s = string_value(v).trim().to_string();
    if s == "--" {
        String::new()
    } else {
        s
    }
}

/// Reads the SMS object IDs from `mmcli --messaging-list-sms -J`.
/// mmcli prints the list under one dotted key ("modem.messaging.sms");
/// the nested form is accepted too.
pub fn sms_ids(raw: &Value) -> Vec<String> {
    let flat = raw.get("modem.messaging.sms");
    let paths = match flat {
        Some(Value::Array(a)) => a.clone(),
        _ => as_list(nested(raw, &["modem", "messaging", "sms"])),
    };
    let mut ids = Vec::new();
    for p in &paths {
        let id = string_value(p);
        let id = id.rsplit('/').next().unwrap_or("");
        if numeric_id(id) {
            ids.push(id.to_string());
        }
    }
    ids
}

pub type Message = BTreeMap<&'static str, String>;

/// Flattens `mmcli -s <id> -J` into what the inbox shows.
pub fn sms_message(id: &str, raw: &Value) -> Message {
    let content = nested(raw, &["sms", "content"]);
    let props = nested(raw, &["sms", "properties"]);
    let get = |v: &Value, k: &str| mm_value(v.get(k).unwrap_or(&Value::Null));
    let direction = if get(props, "pdu-type") == "submit" { "out" } else { "in" };
    Message::from([
        ("id", id.to_string()),
        ("number", get(content, "number")),
        ("text", get(content, "text")),
        ("state", get(props, "state")),
        ("timestamp", get(props, "timestamp")),
        ("storage", get(props, "storage")),
        ("direction", direction.to_string()),
    ])
}

/// Orders the inbox newest first, with undated drafts on top.
pub fn newer_sms(a: &Message, b: &Message) -> bool {
    if a["timestamp"].is_empty() != b["timestamp"].is_empty() {
        return a["timestamp"].is_empty();
    }
    a["timestamp"] > b["timestamp"]
}

/// Flattens `mmcli -b <id> -J`. A "default-attach" bearer is the network's LTE
/// attach context; "default" bearers carry the data session.
pub fn bearer_view(raw: &Value) -> BTreeMap<&'static str, String> {
    let b = raw.get("bearer").unwrap_or(&Value::Null);
    let v4 = b.get("ipv4-config").unwrap_or(&Value::Null);
    let field = |v: &Value, k: &str| mm_value(v.get(k).unwrap_or(&Value::Null));
    let mut ipv4 = field(v4, "address");
    if !ipv4.is_empty() && !field(v4, "prefix").is_empty() {
        ipv4.push('/');
        ipv4.push_str(&field(v4, "prefix"));
    }
    let dns: Vec<String> = as_list(v4.get("dns").unwrap_or(&Value::Null)).iter().map(string_value).collect();
    BTreeMap::from([
        ("type", field(b, "type")),
        ("apn", mm_value(nested(b, &["properties", "apn"]))),
        ("ipType", mm_value(nested(b, &["properties", "ip-type"]))),
        ("connected", mm_value(nested(b, &["status", "connected"]))),
        ("interface", mm_value(nested(b, &["status", "interface"]))),
        ("ipv4", ipv4),
        ("ipv6", mm_value(nested(b, &["ipv6-config", "address"]))),
        ("dns", dns.join(", ")),
    ])
}

#[derive(Debug, Default, PartialEq)]
pub struct SignalView {
    pub rate: i64,
    pub tech: String,
    pub values: BTreeMap<String, f64>,
}

impl SignalView {
    /// JSON like Go's `encoding/json`: whole numbers print without a fraction.
    pub fn to_value(&self) -> Value {
        let values: serde_json::Map<String, Value> = self
            .values
            .iter()
            .map(|(k, v)| {
                let n = if v.fract() == 0.0 && v.abs() < 1e15 { json!(*v as i64) } else { json!(v) };
                (k.clone(), n)
            })
            .collect();
        json!({"rate": self.rate, "tech": self.tech, "values": values})
    }
}

/// Picks the radio technology that reports values from `mmcli --signal-get -J`.
/// Newer technologies win when several report.
pub fn signal_metrics(raw: &Value) -> SignalView {
    let signal = nested(raw, &["modem", "signal"]);
    let mut view = SignalView { rate: mm_value(nested(signal, &["refresh", "rate"])).parse().unwrap_or(0), ..Default::default() };
    for tech in ["5g", "lte", "umts", "evdo", "cdma1x", "gsm"] {
        let mut values = BTreeMap::new();
        if let Some(map) = signal.get(tech).and_then(Value::as_object) {
            for (key, v) in map {
                if let Ok(n) = mm_value(v).parse::<f64>() {
                    if n.is_finite() {
                        values.insert(key.clone(), n);
                    }
                }
            }
        }
        if !values.is_empty() {
            view.tech = tech.to_string();
            view.values = values;
            break;
        }
    }
    view
}

/// Extended signal polling is off after every ModemManager start. Turn it on
/// when the UI reads the modem, at most once a minute per modem.
static SIGNAL_SETUP: Mutex<Option<HashMap<String, Instant>>> = Mutex::new(None);

pub async fn ensure_signal_polling(modem: &str, view: &SignalView) -> bool {
    if view.rate > 0 {
        return false;
    }
    {
        let mut guard = SIGNAL_SETUP.lock().unwrap();
        let last = guard.get_or_insert_with(HashMap::new);
        if last.get(modem).is_some_and(|t| t.elapsed() < Duration::from_secs(60)) {
            return false;
        }
        last.insert(modem.to_string(), Instant::now());
    }
    run("mmcli", &["-m", modem, "--signal-setup=10"]).await.1.is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn j(text: &str) -> Value {
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn sms_paths_flat_key() {
        // mmcli 1.2x prints the list under one dotted key.
        let raw = j(r#"{"modem.messaging.sms":["/org/freedesktop/ModemManager1/SMS/6","/org/freedesktop/ModemManager1/SMS/0"]}"#);
        assert_eq!(sms_ids(&raw), vec!["6", "0"]);
        assert_eq!(sms_ids(&j(r#"{"modem":{"messaging":{"sms":["/org/x/SMS/3"]}}}"#)), vec!["3"]);
    }

    #[test]
    fn sms_message_fields() {
        let raw = j(r#"{"sms":{"content":{"data":"--","number":"+94770000000","text":"Your balance is 10"},"properties":{"pdu-type":"deliver","state":"received","storage":"sm","timestamp":"2026-11-13T07:49:11+05:30"}}}"#);
        let m = sms_message("6", &raw);
        assert!(m["id"] == "6" && m["number"] == "+94770000000" && m["text"] == "Your balance is 10" && m["state"] == "received" && m["timestamp"] == "2026-11-13T07:49:11+05:30" && m["direction"] == "in", "got {m:?}");
        let draft = sms_message("7", &j(r#"{"sms":{"content":{"number":"+1555","text":"hi"},"properties":{"pdu-type":"submit","state":"unknown","timestamp":"--"}}}"#));
        assert!(draft["direction"] == "out" && draft["timestamp"].is_empty(), "got {draft:?}");
    }

    #[test]
    fn signal_metrics_pick_technology() {
        let raw = j(r#"{"modem":{"signal":{"gsm":{"rssi":"--"},"lte":{"rsrp":"-104.00","rsrq":"-19.00","rssi":"-68.00","snr":"-2.20","error-rate":"--"},"refresh":{"rate":"10"},"umts":{"rscp":"--"}}}}"#);
        let s = signal_metrics(&raw);
        assert!(s.rate == 10 && s.tech == "lte", "got {s:?}");
        assert!(s.values["rsrp"] == -104.0 && s.values["snr"] == -2.2 && s.values["rssi"] == -68.0, "got {:?}", s.values);
        assert!(!s.values.contains_key("error-rate"), "placeholder values must be dropped");
        assert_eq!(s.to_value().to_string(), r#"{"rate":10,"tech":"lte","values":{"rsrp":-104,"rsrq":-19,"rssi":-68,"snr":-2.2}}"#);
        let idle = signal_metrics(&j(r#"{"modem":{"signal":{"lte":{"rsrp":"--"},"refresh":{"rate":"0"}}}}"#));
        assert!(idle.rate == 0 && idle.tech.is_empty() && idle.values.is_empty(), "got {idle:?}");
        assert_eq!(idle.to_value().to_string(), r#"{"rate":0,"tech":"","values":{}}"#);
    }

    #[test]
    fn newer_sms_order() {
        let msg = |t: &str| Message::from([("timestamp", t.to_string())]);
        let (draft, old, recent) = (msg(""), msg("2026-11-12T10:00:00+05:30"), msg("2026-11-13T10:00:00+05:30"));
        assert!(newer_sms(&draft, &recent) && !newer_sms(&recent, &draft) && newer_sms(&recent, &old) && !newer_sms(&old, &recent), "order must be drafts, then newest first");
    }

    #[test]
    fn bearer_view_fields() {
        let raw = j(r#"{"bearer":{"type":"default","ipv4-config":{"address":"10.172.1.235","prefix":"29","dns":["202.69.205.1","202.69.205.2"]},"ipv6-config":{"address":"--"},"properties":{"apn":"internet","ip-type":"ipv4v6","roaming":"allowed"},"status":{"connected":"yes","interface":"wwan0"}}}"#);
        let b = bearer_view(&raw);
        assert!(b["apn"] == "internet" && b["connected"] == "yes" && b["interface"] == "wwan0" && b["ipv4"] == "10.172.1.235/29" && b["ipv6"].is_empty() && b["dns"] == "202.69.205.1, 202.69.205.2" && b["type"] == "default", "got {b:?}");
        assert_eq!(serde_json::to_string(&b).unwrap(), r#"{"apn":"internet","connected":"yes","dns":"202.69.205.1, 202.69.205.2","interface":"wwan0","ipType":"ipv4v6","ipv4":"10.172.1.235/29","ipv6":"","type":"default"}"#);
    }
}
