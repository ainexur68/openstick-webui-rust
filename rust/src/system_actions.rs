//! Services, packages, hostname, time, cron, signals, file operations and
//! diagnostics (system_actions.go), plus boot time firewall restore.

use crate::actions::{valid_diag_host, valid_hostname, valid_package, valid_unit, ActionRequest, Plan, ERR_UNKNOWN_ACTION};
use crate::app::App;
use crate::exec::{command, Cancel, Step};
use crate::files::safe_path;
use crate::linux_auth::valid_linux_username;
use crate::users::valid_linux_password;
use crate::util::{atomic_write, choice, path_err};
use std::sync::Arc;
use std::time::Duration;

pub async fn system_action(app: &Arc<App>, request: &ActionRequest) -> Plan {
    let p = |k: &str| request.p(k);
    match request.action.as_str() {
        "service" => {
            if !valid_unit(p("unit")) || !choice(p("verb"), &["start", "stop", "restart", "enable", "disable", "unmask", "mask", "reset-failed"]) {
                return Err("invalid service or operation".into());
            }
            if p("unit") == "openstick-webui.service" && choice(p("verb"), &["stop", "mask", "disable"]) {
                return Err("use the terminal to disable this console; this would end your session".into());
            }
            Ok(vec![Step::cmd("systemctl", &[p("verb"), p("unit")])])
        }
        "package.update" => Ok(vec![Step::cmd("apt-get", &["update"])]),
        "package.upgrade" => Ok(vec![Step::cmd("apt-get", &["-y", "-o", "Dpkg::Options::=--force-confold", "upgrade"])]),
        "package.install" | "package.remove" => {
            let packages: Vec<&str> = p("packages").split_whitespace().collect();
            if packages.is_empty() || packages.len() > 30 {
                return Err("provide 1\u{2013}30 package names".into());
            }
            for name in &packages {
                if !valid_package(name) {
                    return Err(format!("invalid package name: {name}"));
                }
                if request.action == "package.remove" && choice(name, &["systemd", "openssh-server", "network-manager", "sudo", "libc6", "nftables"]) {
                    return Err("remove critical system packages only through the terminal".into());
                }
            }
            let verb = request.action.trim_start_matches("package.");
            let mut args = vec!["-y", "-o", "Dpkg::Options::=--force-confold", verb];
            args.extend(packages);
            Ok(vec![Step::cmd("apt-get", &args)])
        }
        "system.hostname" => {
            if !valid_hostname(p("hostname")) {
                return Err("invalid hostname".into());
            }
            Ok(vec![Step::cmd("hostnamectl", &["set-hostname", p("hostname")])])
        }
        "system.timezone" => {
            let zone = p("timezone");
            if zone.contains("..") || zone.starts_with('/') {
                return Err("invalid timezone".into());
            }
            if std::fs::metadata(crate::util::join_path(&["/usr/share/zoneinfo", zone])).is_err() {
                return Err("unknown timezone".into());
            }
            Ok(vec![Step::cmd("timedatectl", &["set-timezone", zone])])
        }
        "system.ntp" => {
            if !choice(p("enabled"), &["true", "false"]) {
                return Err("invalid NTP state".into());
            }
            Ok(vec![Step::cmd("timedatectl", &["set-ntp", p("enabled")])])
        }
        "system.reboot" | "system.poweroff" => {
            // Delay so HTTP and job creation can complete before the connection drops.
            let verb = request.action.trim_start_matches("system.");
            Ok(vec![Step::cmd("sleep", &["3"]), Step::cmd("systemctl", &[verb])])
        }
        "system.linux-password" => {
            if !valid_linux_username(p("user")) || !valid_linux_password(p("password")) {
                return Err("valid user and password of 8\u{2013}512 characters required (no colon/NUL/newline)".into());
            }
            Ok(vec![Step::cmd_input("chpasswd", &[], format!("{}:{}\n", p("user"), p("password")))])
        }
        "system.cron" => {
            let file = app.state.join("root.crontab");
            atomic_write(&file, format!("{}\n", p("config")).as_bytes(), 0o600).map_err(|e| e.to_string())?;
            Ok(vec![Step::cmd("crontab", &[&file.to_string_lossy()])])
        }
        "process.signal" => {
            let pid: i64 = p("pid").parse().map_err(|_| "invalid or protected process".to_string())?;
            if pid < 2 || pid == std::process::id() as i64 {
                return Err("invalid or protected process".into());
            }
            if !choice(p("signal"), &["TERM", "KILL", "HUP"]) {
                return Err("unsupported signal".into());
            }
            Ok(vec![Step::cmd("kill", &[&format!("-{}", p("signal")), p("pid")])])
        }
        "file.mkdir" => {
            let path = safe_path(p("path"))?;
            use std::os::unix::fs::DirBuilderExt;
            std::fs::DirBuilder::new().mode(0o755).create(&path).map_err(|e| path_err("mkdir", &path, &e))?;
            Ok(vec![])
        }
        "file.rename" => {
            let from = safe_path(p("path"))?;
            let to = safe_path(p("destination"))?;
            if std::fs::symlink_metadata(&to).is_ok() {
                return Err("destination already exists".into());
            }
            std::fs::rename(&from, &to).map_err(|e| format!("rename {from} {to}: {}", crate::util::os_msg(&e)))?;
            Ok(vec![])
        }
        "file.delete" => {
            let path = safe_path(p("path"))?;
            // Non-recursive by design. Never recursively remove a system directory.
            let md = std::fs::symlink_metadata(&path).map_err(|e| path_err("remove", &path, &e))?;
            let res = if md.is_dir() { std::fs::remove_dir(&path) } else { std::fs::remove_file(&path) };
            res.map_err(|e| path_err("remove", &path, &e))?;
            Ok(vec![])
        }
        "diagnostic" => {
            let host = p("host");
            if !valid_diag_host(host) {
                return Err("invalid host".into());
            }
            match p("type") {
                "ping" => Ok(vec![Step::cmd("ping", &["-c", "4", "-W", "3", host])]),
                "dns" => Ok(vec![Step::cmd("getent", &["ahosts", host])]),
                "trace" => Ok(vec![Step::cmd("traceroute", &["-m", "15", "-w", "2", host])]),
                _ => Err("unknown diagnostic".into()),
            }
        }
        _ => Err(ERR_UNKNOWN_ACTION.into()),
    }
}

/// Makes the fixed firewall table persistent without requiring another daemon.
pub async fn restore_firewall(app: &App) {
    let path = app.state.join("firewall.nft");
    if std::fs::metadata(&path).is_err() {
        return;
    }
    let (out, res) = command(&Cancel::new(), Some(Duration::from_secs(10)), "", "nft", &["-f", &path.to_string_lossy()]).await;
    app.audit("firewall.boot", &out, res.is_ok());
}
