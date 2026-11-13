//! Saving the Wi-Fi boot preference after (dis)connecting (wifi_persistence.go).

use crate::actions::valid_uuid;
use crate::exec::{command, BoxFuture, Cancel, JobCtx, Step};
use crate::monitor::nm_rows;
use crate::util::choice;

/// Abstraction over running `nmcli`, so tests can script the replies.
pub trait Nmcli: Send + Sync {
    fn call(&self, args: Vec<String>) -> BoxFuture<(String, Result<(), String>)>;
}

pub struct RealNmcli {
    pub cancel: Cancel,
}

impl Nmcli for RealNmcli {
    fn call(&self, args: Vec<String>) -> BoxFuture<(String, Result<(), String>)> {
        let cancel = self.cancel.clone();
        Box::pin(async move {
            let refs: Vec<&str> = args.iter().map(String::as_str).collect();
            command(&cancel, None, "", "nmcli", &refs).await
        })
    }
}

/// Runs inside the serialized mutation job, not while planning the action: the
/// connection created by wifi.connect/hotspot does not exist until activation.
pub fn wifi_autoconnect_step(uuid: &str, iface: &str, enabled: bool) -> Step {
    let (uuid, iface) = (uuid.to_string(), iface.to_string());
    Step::func("Save Wi-Fi boot preference", move |ctx: JobCtx| async move {
        let nmcli = RealNmcli { cancel: ctx.cancel.clone() };
        persist_wifi_autoconnect(&ctx, &nmcli, &uuid, &iface, enabled).await
    })
}

pub async fn persist_wifi_autoconnect(ctx: &JobCtx, nmcli: &dyn Nmcli, uuid: &str, iface: &str, enabled: bool) -> Result<(), String> {
    let mut uuid = uuid.to_string();
    let s = |v: &[&str]| -> Vec<String> { v.iter().map(|x| x.to_string()).collect() };
    if uuid.is_empty() {
        // nmcli device wifi connect may choose the interface itself. Resolve the
        // actual active profile rather than guessing from a non-unique SSID/name.
        let (out, res) = nmcli.call(s(&["-t", "-f", "UUID,TYPE,DEVICE", "connection", "show", "--active"])).await;
        if let Err(e) = res {
            return Err(format!("read active Wi-Fi connection: {}: {e}", out.trim()));
        }
        for row in nm_rows(&out) {
            if row.len() != 3 || !valid_uuid(&row[0]) || !choice(&row[1], &["802-11-wireless", "wifi"]) || !iface.is_empty() && row[2] != iface {
                continue;
            }
            if !uuid.is_empty() {
                return Err("multiple active Wi-Fi connections; specify an interface to save its boot preference".into());
            }
            uuid = row[0].clone();
        }
        if uuid.is_empty() {
            return Err("no active Wi-Fi connection found to save its boot preference".into());
        }
    }
    if !valid_uuid(&uuid) {
        return Err("a valid connection UUID is required".into());
    }
    let (out, res) = nmcli.call(s(&["-g", "connection.type", "connection", "show", "uuid", &uuid])).await;
    if let Err(e) = res {
        return Err(format!("read connection type: {}: {e}", out.trim()));
    }
    if !choice(out.trim(), &["802-11-wireless", "wifi"]) {
        // Generic profile controls must not alter USB, bridge or cellular boot policy.
        return Ok(());
    }
    let mut args = s(&["connection", "modify", "uuid", &uuid, "connection.autoconnect", if enabled { "yes" } else { "no" }]);
    if enabled {
        // NetworkManager's highest priority makes the user's explicit choice win
        // over default saved profiles. Among equal priorities NM chooses the most
        // recently activated profile, so switching back to client mode wins too.
        args.extend(s(&["connection.autoconnect-priority", "999"]));
    }
    let (out, res) = nmcli.call(args).await;
    ctx.out.write_str(&out);
    if let Err(e) = res {
        return Err(format!("save Wi-Fi boot preference: {e}"));
    }
    if enabled {
        ctx.out.write_str("Wi-Fi autoconnect enabled; this profile is preferred after reboot.\n");
    } else {
        ctx.out.write_str("Wi-Fi autoconnect disabled; this profile will stay disconnected after reboot.\n");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::ActionRequest;
    use crate::exec::Out;
    use std::sync::Mutex;

    const WIFI: &str = "c45ef127-9d41-4c28-87fb-49ad65463d78";
    const OTHER: &str = "6d73d069-b482-41ec-bbc2-f769089700cb";

    struct Reply {
        args: Vec<String>,
        out: String,
        err: Option<String>,
    }

    /// Scripted nmcli: asserts each call against the expected argument vector.
    struct Fake {
        replies: Mutex<std::collections::VecDeque<Reply>>,
    }

    impl Fake {
        fn new(replies: Vec<Reply>) -> Fake {
            Fake { replies: Mutex::new(replies.into()) }
        }
        fn finished(&self) {
            assert!(self.replies.lock().unwrap().is_empty(), "not every expected nmcli command ran");
        }
    }

    impl Nmcli for Fake {
        fn call(&self, args: Vec<String>) -> BoxFuture<(String, Result<(), String>)> {
            let reply = self.replies.lock().unwrap().pop_front().unwrap_or_else(|| panic!("unexpected nmcli command: {args:?}"));
            assert_eq!(args, reply.args, "nmcli arguments");
            Box::pin(async move { (reply.out, reply.err.map_or(Ok(()), Err)) })
        }
    }

    fn r(args: &[&str], out: &str) -> Reply {
        Reply { args: args.iter().map(|s| s.to_string()).collect(), out: out.into(), err: None }
    }
    fn type_query(uuid: &str) -> Vec<String> {
        ["-g", "connection.type", "connection", "show", "uuid", uuid].iter().map(|s| s.to_string()).collect()
    }
    fn tq(uuid: &str, out: &str) -> Reply {
        Reply { args: type_query(uuid), out: out.into(), err: None }
    }
    fn ctx() -> JobCtx {
        JobCtx { cancel: Cancel::new(), out: Out::new(4096) }
    }
    const ACTIVE: [&str; 6] = ["-t", "-f", "UUID,TYPE,DEVICE", "connection", "show", "--active"];

    #[tokio::test]
    async fn autoconnect_persists_explicit_choice() {
        for kind in ["802-11-wireless", "wifi"] {
            for enabled in [true, false] {
                let mut modify = vec!["connection", "modify", "uuid", WIFI, "connection.autoconnect", if enabled { "yes" } else { "no" }];
                if enabled {
                    modify.extend(["connection.autoconnect-priority", "999"]);
                }
                let fake = Fake::new(vec![tq(WIFI, &format!("{kind}\n")), r(&modify, "")]);
                let c = ctx();
                persist_wifi_autoconnect(&c, &fake, WIFI, "", enabled).await.unwrap();
                fake.finished();
                assert!(c.out.text().contains("after reboot"), "missing persistence feedback: {}", c.out.text());
            }
        }
    }

    #[tokio::test]
    async fn autoconnect_preserves_other_profile_types() {
        for kind in ["802-3-ethernet", "bridge", "gsm", "wireguard"] {
            for enabled in [true, false] {
                let fake = Fake::new(vec![tq(WIFI, &format!("{kind}\n"))]);
                persist_wifi_autoconnect(&ctx(), &fake, WIFI, "", enabled).await.unwrap();
                fake.finished();
            }
        }
    }

    #[tokio::test]
    async fn autoconnect_resolves_only_the_selected_radio() {
        let active = format!("{OTHER}:802-11-wireless:wlan1\n{WIFI}:802-11-wireless:wlan0\n");
        for iface in ["wlan0", ""] {
            let mut replies = vec![r(&ACTIVE, &active)];
            if !iface.is_empty() {
                replies.push(tq(WIFI, "802-11-wireless\n"));
                replies.push(r(&["connection", "modify", "uuid", WIFI, "connection.autoconnect", "yes", "connection.autoconnect-priority", "999"], ""));
            }
            let fake = Fake::new(replies);
            let res = persist_wifi_autoconnect(&ctx(), &fake, "", iface, true).await;
            if iface.is_empty() {
                assert!(res.unwrap_err().contains("multiple active Wi-Fi"), "ambiguous radios must not modify any profile");
            } else {
                res.unwrap();
            }
            fake.finished();
        }
    }

    #[tokio::test]
    async fn autoconnect_resolves_an_automatically_chosen_radio() {
        let fake = Fake::new(vec![
            r(&ACTIVE, &format!("{OTHER}:bridge:br0\n{WIFI}:802-11-wireless:wlan0\n")),
            tq(WIFI, "802-11-wireless\n"),
            r(&["connection", "modify", "uuid", WIFI, "connection.autoconnect", "yes", "connection.autoconnect-priority", "999"], ""),
        ]);
        persist_wifi_autoconnect(&ctx(), &fake, "", "", true).await.unwrap();
        fake.finished();
    }

    #[tokio::test]
    async fn autoconnect_missing_profile_and_read_failures() {
        let cases: Vec<(&str, Vec<Reply>)> = vec![
            ("--help", vec![]),
            ("", vec![Reply { args: ACTIVE.iter().map(|s| s.to_string()).collect(), out: String::new(), err: Some("NetworkManager unavailable".into()) }]),
            ("", vec![r(&ACTIVE, &format!("{OTHER}:bridge:br0\n"))]),
            (WIFI, vec![Reply { args: type_query(WIFI), out: String::new(), err: Some("profile disappeared".into()) }]),
        ];
        for (uuid, replies) in cases {
            let fake = Fake::new(replies);
            assert!(persist_wifi_autoconnect(&ctx(), &fake, uuid, "wlan0", true).await.is_err(), "must report failure without modifying an unrelated profile");
            fake.finished();
        }
    }

    #[tokio::test]
    async fn autoconnect_save_failure_is_not_reported_as_success() {
        let fake = Fake::new(vec![
            tq(WIFI, "802-11-wireless\n"),
            Reply { args: ["connection", "modify", "uuid", WIFI, "connection.autoconnect", "yes", "connection.autoconnect-priority", "999"].iter().map(|s| s.to_string()).collect(), out: "Cannot save profile\n".into(), err: Some("read-only filesystem".into()) },
        ]);
        let c = ctx();
        let err = persist_wifi_autoconnect(&c, &fake, WIFI, "", true).await.unwrap_err();
        assert!(err.contains("read-only filesystem") && !c.out.text().contains("preferred after reboot") && c.out.text().contains("Cannot save profile"), "{err} / {}", c.out.text());
    }

    #[test]
    fn persistence_action_ordering() {
        for action in ["profile.up", "profile.down", "profile.delete", "wifi.connect"] {
            let r = ActionRequest::new(action, &[("uuid", WIFI), ("ssid", "Client network"), ("interface", "wlan0")]);
            let steps = crate::network_actions::network_action(&r).unwrap();
            if action == "profile.delete" {
                assert!(steps.len() == 1 && steps[0].run.is_none(), "deleting a profile must not run boot-preference updates");
                continue;
            }
            assert_eq!(steps.len(), 2, "expected activation/disconnection and persistence");
            let (persist, change) = if action == "profile.down" { (0, 1) } else { (1, 0) };
            assert!(steps[persist].run.is_some() && steps[change].name == "nmcli" && steps[change].run.is_none(), "save preference after a successful connection, but before disconnection");
        }
    }

    #[tokio::test]
    async fn failed_hotspot_activation_does_not_save_boot_preference() {
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::Arc;
        let req = ActionRequest::new("wifi.hotspot", &[("interface", "wlan0"), ("ssid", "Test"), ("password", "not-a-real-password")]);
        let mut steps = crate::hotspot::hotspot_steps(&req, "br0", WIFI).unwrap();
        // Exercise job short-circuiting without creating profiles or switching a radio.
        steps[0] = Step::func("create", |_| async { Ok(()) });
        steps[1] = Step::func("up", |_| async { Err("AP activation failed".to_string()) });
        let persisted = Arc::new(AtomicBool::new(false));
        let flag = persisted.clone();
        steps[2] = Step::func("persist", move |_| async move {
            flag.store(true, Ordering::SeqCst);
            Ok(())
        });
        let app = crate::test_support::test_app();
        let id = app.start_job("wifi.hotspot", steps).unwrap();
        let status = crate::test_support::wait_job(&app, &id).await;
        assert!(!persisted.load(Ordering::SeqCst) && status == "failed", "failed hotspot must not replace the saved boot preference");
    }
}
