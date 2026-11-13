//! Battery telemetry and the independent screen/button daemon client (hardware.go).

use crate::actions::{ActionRequest, Plan, ERR_UNKNOWN_ACTION};
use crate::app::App;
use crate::exec::Step;
use crate::http::{respond, Resp, Rq};
use crate::util::{choice, os_msg};
use serde::Serialize;
use serde_json::{json, Map, Value};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

pub const DEVICE_SOCKET: &str = "/run/openstick-device/control.sock";

#[derive(Serialize, Debug, Default)]
pub struct BatteryInfo {
    pub available: bool,
    pub name: String,
    pub voltage_v: Option<f64>,
    pub health: String,
    pub reported_status: String,
    pub uncalibrated_capacity_percent: Option<i64>,
    pub design_capacity_mah: Option<f64>,
    pub design_energy_wh: Option<f64>,
    pub design_max_voltage_v: Option<f64>,
    pub charging_verified: bool,
    pub charge_control_available: bool,
}

/// Deliberately read-only. BMS status without a charger supplier is not proof of
/// current direction; the inherited OCV capacity curve is not calibrated either.
pub fn battery_status(directory: &Path) -> BatteryInfo {
    let mut result = BatteryInfo { name: "pm8916-bms-vm".into(), ..Default::default() };
    if !directory.is_dir() {
        return result;
    }
    result.available = true;
    let read = |name: &str| std::fs::read_to_string(directory.join(name)).unwrap_or_default().trim().to_string();
    let number = |name: &str, scale: f64| -> Option<f64> {
        match read(name).parse::<i64>() {
            Ok(v) if v > 0 => Some(v as f64 / scale),
            _ => None,
        }
    };
    result.voltage_v = number("voltage_now", 1e6);
    result.design_capacity_mah = number("charge_full_design", 1e3);
    result.design_energy_wh = number("energy_full_design", 1e6);
    result.design_max_voltage_v = number("voltage_max_design", 1e6);
    result.health = read("health");
    result.reported_status = read("status");
    if let Ok(v) = read("capacity").parse::<i64>() {
        if (0..=100).contains(&v) {
            result.uncalibrated_capacity_percent = Some(v);
        }
    }
    result
}

/// One JSON request/response exchange with the device daemon (2 second budget).
pub async fn device_request_at(path: &str, request: &Value) -> Result<Map<String, Value>, String> {
    let exchange = async {
        let mut conn = tokio::net::UnixStream::connect(path).await.map_err(|e| format!("independent device daemon unavailable: dial unix {path}: {}", os_msg(&e)))?;
        let mut line = serde_json::to_vec(request).map_err(|e| e.to_string())?;
        line.push(b'\n');
        conn.write_all(&line).await.map_err(|e| e.to_string())?;
        let mut buf = Vec::new();
        let mut chunk = [0u8; 4096];
        let reply: Value = loop {
            let mut stream = serde_json::Deserializer::from_slice(&buf).into_iter::<Value>();
            match stream.next() {
                Some(Ok(v)) => break v,
                Some(Err(e)) if !e.is_eof() => return Err(format!("device daemon response: {e}")),
                _ => {}
            }
            if buf.len() >= 64 << 10 {
                return Err("device daemon response: response too large".into());
            }
            match conn.read(&mut chunk).await {
                Ok(0) => return Err("device daemon response: unexpected EOF".into()),
                Ok(n) => buf.extend_from_slice(&chunk[..n]),
                Err(e) => return Err(format!("device daemon response: {e}")),
            }
        };
        if reply.get("ok").and_then(Value::as_bool) != Some(true) {
            return Err(format!("device daemon: {}", reply.get("error").and_then(Value::as_str).unwrap_or("")));
        }
        match reply.get("state").and_then(Value::as_object) {
            Some(s) => Ok(s.clone()),
            None => Err("device daemon returned no status".into()),
        }
    };
    match tokio::time::timeout(Duration::from_secs(2), exchange).await {
        Ok(r) => r,
        Err(_) => Err("independent device daemon unavailable: i/o timeout".into()),
    }
}

pub async fn hardware(_app: &Arc<App>, _rq: Rq) -> Resp {
    let reply = device_request_at(DEVICE_SOCKET, &json!({"op": "status"})).await;
    let (state, error) = match reply {
        Ok(s) => (Some(s), String::new()),
        Err(e) => (None, e),
    };
    respond(&json!({
        "battery": battery_status(Path::new("/sys/class/power_supply/pm8916-bms-vm")),
        "device": {"available": error.is_empty(), "state": state, "error": error},
    }))
}

pub fn hardware_request(request: &ActionRequest) -> Result<Value, String> {
    match request.action.as_str() {
        "hardware.screen" => {
            if request.param_count() != 1 || !choice(request.p("operation"), &["wake", "sleep", "toggle", "next_page", "previous_page"]) {
                return Err("select a supported display operation".into());
            }
            Ok(json!({"op": format!("display.{}", request.p("operation"))}))
        }
        "hardware.configure" => {
            if request.param_count() != 4 {
                return Err("all four device settings are required".into());
            }
            let mut config = Map::new();
            for (key, lo, hi) in [("screen_sleep_seconds", 0i64, 86400i64), ("double_click_ms", 200, 800)] {
                match request.p(key).parse::<i64>() {
                    Ok(v) if v >= lo && v <= hi => {
                        config.insert(key.into(), json!(v));
                    }
                    _ => return Err(format!("{key} must be an integer between {lo} and {hi}")),
                }
            }
            for key in ["single_click", "double_click"] {
                if !choice(request.p(key), &["display.toggle", "display.wake", "display.sleep", "display.next_page", "display.previous_page", "none", "hook"]) {
                    return Err(format!("unsupported {key} macro"));
                }
                config.insert(key.into(), json!(request.p(key)));
            }
            Ok(json!({"op": "configure", "config": config}))
        }
        _ => Err(ERR_UNKNOWN_ACTION.into()),
    }
}

pub fn hardware_action(request: &ActionRequest) -> Plan {
    let message = hardware_request(request)?;
    Ok(vec![Step::func("Independent screen/button daemon", move |ctx| async move {
        let state = device_request_at(DEVICE_SOCKET, &message).await?;
        ctx.out.write_str(&format!("{}\n", serde_json::to_string(&state).unwrap_or_default()));
        Ok(())
    })])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn battery_read_only_telemetry() {
        let dir = tempfile::tempdir().unwrap();
        for (name, value) in [("voltage_now", "4123000"), ("health", "Good"), ("status", "Discharging"), ("capacity", "94"), ("charge_full_design", "2100000"), ("energy_full_design", "7980000"), ("voltage_max_design", "4350000")] {
            std::fs::write(dir.path().join(name), format!("{value}\n")).unwrap();
        }
        let info = battery_status(dir.path());
        assert!(info.available);
        assert_eq!(info.voltage_v, Some(4.123));
        assert_eq!(info.design_capacity_mah, Some(2100.0));
        assert_eq!(info.design_max_voltage_v, Some(4.35));
        assert!(!info.charging_verified && !info.charge_control_available);
        assert_eq!(info.uncalibrated_capacity_percent, Some(94));
        let missing = battery_status(&dir.path().join("missing"));
        assert!(!missing.available && missing.voltage_v.is_none());
        std::fs::write(dir.path().join("voltage_now"), "bad").unwrap();
        assert!(battery_status(dir.path()).voltage_v.is_none(), "invalid voltage was accepted");
    }

    #[test]
    fn hardware_request_validation() {
        let valid = [("screen_sleep_seconds", "60"), ("double_click_ms", "350"), ("single_click", "display.toggle"), ("double_click", "display.next_page")];
        assert!(hardware_request(&ActionRequest::new("hardware.configure", &valid)).is_ok());
        for (key, value) in [("screen_sleep_seconds", "-1"), ("double_click_ms", "900"), ("single_click", "reboot; rm -rf /"), ("double_click", "sh")] {
            let params: Vec<(&str, &str)> = valid.iter().map(|(k, v)| if *k == key { (*k, value) } else { (*k, *v) }).collect();
            assert!(hardware_request(&ActionRequest::new("hardware.configure", &params)).is_err(), "accepted invalid {key}");
        }
        for operation in ["hook", "reboot", "wake;reboot", ""] {
            assert!(hardware_request(&ActionRequest::new("hardware.screen", &[("operation", operation)])).is_err(), "accepted invalid operation {operation:?}");
        }
    }

    #[tokio::test]
    async fn device_socket_protocol() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("s");
        let listener = tokio::net::UnixListener::bind(&path).unwrap();
        let server = tokio::spawn(async move {
            let (mut conn, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 256];
            let n = conn.read(&mut buf).await.unwrap();
            let req: Value = serde_json::from_slice(&buf[..n]).unwrap();
            assert_eq!(req["op"], "status");
            conn.write_all(b"{\"ok\":true,\"state\":{\"awake\":false}}\n").await.unwrap();
        });
        let state = device_request_at(path.to_str().unwrap(), &json!({"op": "status"})).await.unwrap();
        assert_eq!(state["awake"], Value::Bool(false));
        server.await.unwrap();
        let missing = device_request_at(&format!("{}missing", path.display()), &json!({"op": "status"})).await;
        assert!(missing.unwrap_err().contains("unavailable"), "missing daemon must be an explicit error");
    }
}
