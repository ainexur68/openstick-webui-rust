//! ModemManager (`mmcli`) actions (modem_actions.go).

use crate::actions::{numeric_id, ActionRequest, Plan, ERR_UNKNOWN_ACTION};
use crate::exec::{run, Step, command};
use crate::util::{all_bytes, choice, is_alnum, is_digit};

fn valid_apn(v: &str) -> bool {
    all_bytes(v, 1, 100, |c| is_alnum(c) || b"._-".contains(&c))
}

/// `^(2g|3g|4g|5g|any)(\|(2g|3g|4g|5g))*$`
fn valid_modes(v: &str) -> bool {
    let mut parts = v.split('|');
    let first = parts.next().unwrap_or("");
    choice(first, &["2g", "3g", "4g", "5g", "any"]) && parts.all(|p| choice(p, &["2g", "3g", "4g", "5g"]))
}

fn valid_number(v: &str) -> bool {
    let digits = v.strip_prefix('+').unwrap_or(v);
    all_bytes(digits, 3, 20, is_digit)
}

pub fn modem_action(request: &ActionRequest) -> Plan {
    let p = |k: &str| request.p(k);
    let id = if p("modem").is_empty() { "0" } else { p("modem") };
    if !numeric_id(id) {
        return Err("invalid modem ID".into());
    }
    let mut args: Vec<String> = vec!["-m".into(), id.into()];
    match request.action.as_str() {
        "modem.enable" => args.push("--enable".into()),
        "modem.disable" => args.push("--disable".into()),
        "modem.reset" => args.push("--reset".into()),
        "modem.connect" => {
            if !valid_apn(p("apn")) {
                return Err("invalid APN".into());
            }
            let mut settings = format!("apn={}", p("apn"));
            if !p("ip-type").is_empty() {
                if !choice(p("ip-type"), &["ipv4", "ipv6", "ipv4v6"]) {
                    return Err("invalid IP type".into());
                }
                settings.push_str(&format!(",ip-type={}", p("ip-type")));
            }
            args.push(format!("--simple-connect={settings}"));
        }
        "modem.disconnect" => args.push("--simple-disconnect".into()),
        "modem.scan" => {
            args.push("--3gpp-scan".into());
            args.push("--timeout=120".into());
        }
        "modem.register" => {
            if p("operator").is_empty() {
                args.push("--3gpp-register-home".into());
            } else {
                if !all_bytes(p("operator"), 5, 6, is_digit) {
                    return Err("operator code must be 5\u{2013}6 digits".into());
                }
                args.push(format!("--3gpp-register-in-operator={}", p("operator")));
            }
        }
        "modem.modes" => {
            if !valid_modes(p("allowed")) {
                return Err("invalid allowed modes".into());
            }
            args.push(format!("--set-allowed-modes={}", p("allowed")));
            if !p("preferred").is_empty() {
                if !choice(p("preferred"), &["none", "2g", "3g", "4g", "5g"]) {
                    return Err("invalid preferred mode".into());
                }
                // A preference only means something among several allowed modes.
                if p("preferred") != "none" && !p("allowed").contains('|') {
                    return Err(format!("a preferred mode needs at least two allowed modes; use preferred none with {} only", p("allowed")));
                }
                if p("preferred") != "none" && !format!("|{}|", p("allowed")).contains(&format!("|{}|", p("preferred"))) {
                    return Err("the preferred mode must be one of the allowed modes".into());
                }
                args.push(format!("--set-preferred-mode={}", p("preferred")));
            }
        }
        "modem.bands" => {
            if !all_bytes(p("bands"), 1, 500, |c| c.is_ascii_lowercase() || is_digit(c) || c == b'|' || c == b'-') {
                return Err("invalid band list".into());
            }
            args.push(format!("--set-current-bands={}", p("bands")));
        }
        "modem.signal" => args.push("--signal-setup=10".into()),
        "modem.power" => {
            if !choice(p("state"), &["on", "low", "off"]) {
                return Err("invalid power state".into());
            }
            args.push(format!("--set-power-state-{}", p("state")));
        }
        "modem.at" => {
            let cmd = p("command");
            if !cmd.to_uppercase().starts_with("AT") || cmd.len() > 500 || cmd.contains(['\r', '\n']) {
                return Err("enter a single AT command".into());
            }
            args.push(format!("--command={cmd}"));
        }
        "modem.ussd" => {
            let cmd = p("command");
            if cmd.is_empty() || cmd.len() > 160 || cmd.contains(['\r', '\n']) {
                return Err("invalid USSD code".into());
            }
            args.push(format!("--3gpp-ussd-initiate={cmd}"));
        }
        "sim.pin" | "sim.enable-pin" | "sim.disable-pin" | "sim.change-pin" | "sim.puk" => {
            if !numeric_id(p("sim")) {
                return Err("SIM ID is required (SIM must be detected)".into());
            }
            let pin = |v: &str| all_bytes(v, 4, 8, is_digit);
            if !pin(p("pin")) {
                return Err("PIN must be 4\u{2013}8 digits".into());
            }
            args = vec!["-i".into(), p("sim").into(), format!("--pin={}", p("pin"))];
            match request.action.as_str() {
                "sim.enable-pin" => args.push("--enable-pin".into()),
                "sim.disable-pin" => args.push("--disable-pin".into()),
                "sim.change-pin" => {
                    if !pin(p("new-pin")) {
                        return Err("new PIN must be 4\u{2013}8 digits".into());
                    }
                    args.push(format!("--change-pin={}", p("new-pin")));
                }
                "sim.puk" => {
                    if !all_bytes(p("puk"), 8, 8, is_digit) {
                        return Err("PUK must be 8 digits".into());
                    }
                    args.push(format!("--puk={}", p("puk")));
                }
                _ => {}
            }
        }
        "sms.create" => {
            if !valid_number(p("number")) {
                return Err("invalid destination number".into());
            }
            let text = p("text");
            if text.is_empty() || text.len() > 1600 {
                return Err("message must be 1\u{2013}1600 bytes".into());
            }
            // ModemManager's key-value parser supports single or double-quoted values,
            // but not backslash escapes inside them. Pick a quote not in the message.
            let mut quote = "'";
            if text.contains(quote) {
                quote = "\"";
            }
            if text.contains(quote) {
                return Err("ModemManager cannot encode both quote types in one message; replace one quote type".into());
            }
            args.push(format!("--messaging-create-sms=number='{}',text={quote}{text}{quote}", p("number")));
            if p("send") == "true" {
                return Ok(vec![Step::func("Create and send the message", move |ctx| async move {
                    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
                    let (out, res) = run("mmcli", &refs).await;
                    ctx.out.write_str(&format!("{out}\n"));
                    res?;
                    let id = created_sms_id(&out);
                    if id.is_empty() {
                        return Err("ModemManager did not report the new message ID".into());
                    }
                    // Sending waits for the network, up to mmcli's own 60 seconds;
                    // run() would cut it off after 20.
                    let (out, res) = command(
                        &ctx.cancel,
                        Some(std::time::Duration::from_secs(75)),
                        "",
                        "mmcli",
                        &["-s", &id, "--send", "--timeout=60"],
                    )
                    .await;
                    ctx.out.write_str(&format!("{out}\n"));
                    res
                })]);
            }
        }
        "sms.send" => {
            if !numeric_id(p("sms")) {
                return Err("invalid SMS ID".into());
            }
            args = vec!["-s".into(), p("sms").into(), "--send".into()];
        }
        "sms.delete" => {
            if !numeric_id(p("sms")) {
                return Err("invalid SMS ID".into());
            }
            args.push(format!("--messaging-delete-sms={}", p("sms")));
        }
        _ => return Err(ERR_UNKNOWN_ACTION.into()),
    }
    Ok(vec![Step::cmd_owned("mmcli", args)])
}

/// Reads the ID from "Successfully created new SMS: /org/.../SMS/7" (`/SMS/([0-9]+)`).
fn created_sms_id(out: &str) -> String {
    for (i, m) in out.match_indices("/SMS/") {
        let digits: String = out[i + m.len()..].chars().take_while(char::is_ascii_digit).collect();
        if !digits.is_empty() {
            return digits;
        }
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn created_sms_id_and_send_plan() {
        assert_eq!(created_sms_id("Successfully created new SMS: /org/freedesktop/ModemManager1/SMS/12\n"), "12");
        assert_eq!(created_sms_id("x /SMS/ y /SMS/5"), "5");
        assert!(created_sms_id("error: couldn't create").is_empty(), "no ID expected");
        let r = ActionRequest::new("sms.create", &[("number", "+94770000000"), ("text", "hi"), ("send", "true")]);
        let steps = modem_action(&r).unwrap();
        assert!(steps.len() == 1 && steps[0].run.is_some());
        let r = ActionRequest::new("sms.create", &[("number", "+94770000000"), ("text", "hi")]);
        let steps = modem_action(&r).unwrap();
        assert!(steps.len() == 1 && steps[0].run.is_none());
    }

    #[test]
    fn modem_modes_rejects_impossible_pairs() {
        for (allowed, preferred, ok) in [("4g", "4g", false), ("3g|4g", "2g", false), ("4g", "none", true), ("3g|4g", "4g", true)] {
            let r = ActionRequest::new("modem.modes", &[("allowed", allowed), ("preferred", preferred)]);
            assert_eq!(modem_action(&r).is_ok(), ok, "{allowed}/{preferred}");
        }
        let r = ActionRequest::new("modem.modes", &[("allowed", "4g"), ("preferred", "4g")]);
        assert_eq!(modem_action(&r).err().unwrap(), "a preferred mode needs at least two allowed modes; use preferred none with 4g only");
        let r = ActionRequest::new("modem.modes", &[("allowed", "3g|4g"), ("preferred", "2g")]);
        assert_eq!(modem_action(&r).err().unwrap(), "the preferred mode must be one of the allowed modes");
    }
}
