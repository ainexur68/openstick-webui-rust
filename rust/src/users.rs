//! Local Debian account management (users.go).

use crate::actions::{ActionRequest, Plan, ERR_UNKNOWN_ACTION};
use crate::app::App;
use crate::exec::{run, JobCtx, Step};
use crate::http::{fail, respond, Resp, Rq};
use crate::linux_auth::valid_linux_username;
use crate::util::choice;
use serde::Serialize;
use serde_json::json;
use std::sync::Arc;

#[derive(Serialize, Debug, Clone)]
pub struct LinuxAccount {
    pub username: String,
    pub uid: i64,
    pub gid: i64,
    pub name: String,
    pub home: String,
    pub shell: String,
    pub groups: Vec<String>,
    #[serde(rename = "primaryGroup")]
    pub primary_group: String,
    pub status: String,
    pub sudo: bool,
    pub editable: bool,
}

pub fn parse_accounts(passwd: &str, group: &str) -> Vec<LinuxAccount> {
    let mut accounts = Vec::new();
    for line in passwd.split('\n') {
        let f: Vec<&str> = line.split(':').collect();
        if f.len() != 7 {
            continue;
        }
        let (Ok(uid), Ok(gid)) = (f[2].parse::<i64>(), f[3].parse::<i64>()) else { continue };
        if uid < 0 || gid < 0 {
            continue;
        }
        let mut account = LinuxAccount {
            username: f[0].into(),
            uid,
            gid,
            name: f[4].into(),
            home: f[5].into(),
            shell: f[6].into(),
            status: "unknown".into(),
            groups: vec![],
            primary_group: String::new(),
            sudo: false,
            editable: uid >= 1000 && uid != 65534 && f[0] != "root",
        };
        for gline in group.split('\n') {
            let g: Vec<&str> = gline.split(':').collect();
            if g.len() != 4 {
                continue;
            }
            let gid_match = g[2].parse::<i64>().map(|id| id == gid).unwrap_or(false);
            let mut member = gid_match;
            for u in g[3].split(',') {
                member = member || u == account.username;
            }
            if member {
                if gid_match {
                    account.primary_group = g[0].into();
                }
                account.groups.push(g[0].into());
                account.sudo = account.sudo || g[0] == "sudo";
            }
        }
        account.groups.sort();
        accounts.push(account);
    }
    accounts.sort_by_key(|a| a.uid);
    accounts
}

pub fn local_accounts() -> Result<Vec<LinuxAccount>, String> {
    let passwd = std::fs::read("/etc/passwd").map_err(|e| crate::util::path_err("open", "/etc/passwd", &e))?;
    let group = std::fs::read("/etc/group").map_err(|e| crate::util::path_err("open", "/etc/group", &e))?;
    Ok(parse_accounts(&String::from_utf8_lossy(&passwd), &String::from_utf8_lossy(&group)))
}

pub async fn users(_app: &Arc<App>, rq: Rq) -> Resp {
    let mut accounts = match local_accounts() {
        Ok(a) => a,
        Err(e) => return fail(500, &e),
    };
    // passwd exposes only lock/password status, never password hashes.
    let (statuses, status_res) = run("passwd", &["--status", "--all"]).await;
    let mut by_name = std::collections::HashMap::new();
    for line in statuses.split('\n') {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() > 1 {
            by_name.insert(f[0].to_string(), f[1].to_string());
        }
    }
    for a in &mut accounts {
        if status_res.is_ok() {
            if let Some(st) = by_name.get(&a.username) {
                if choice(st, &["P", "L", "NP"]) {
                    a.status = st.clone();
                }
            }
        }
    }
    let current = rq.session.map(|s| s.username).unwrap_or_default();
    respond(&json!({"users": accounts, "currentUser": current, "statusError": status_res.err().unwrap_or_default()}))
}

pub fn valid_linux_password(password: &str) -> bool {
    password.len() >= 8 && password.len() <= 512 && !password.contains(['\0', '\r', '\n', ':'])
}

pub fn check_user_target(accounts: &[LinuxAccount], request: &ActionRequest, actor: &str) -> Result<(), String> {
    let username = request.p("user");
    for account in accounts {
        if account.username != username {
            continue;
        }
        if request.action == "user.create" {
            return Err("this local account already exists".into());
        }
        if !account.editable {
            return Err("root and system accounts are protected; use the root terminal for exceptional changes".into());
        }
        if username == actor && (choice(&request.action, &["user.delete", "user.lock"]) || request.action == "user.sudo" && request.p("enabled") == "false") {
            return Err("you cannot delete, lock, or remove sudo membership from your own signed-in account".into());
        }
        if request.action == "user.sudo" && request.p("enabled") == "false" && account.primary_group == "sudo" {
            return Err("sudo is this account's primary group; change it through the root terminal first".into());
        }
        return Ok(());
    }
    if request.action == "user.create" {
        return Ok(());
    }
    Err("local account not found".into())
}

pub fn user_action(app: &Arc<App>, request: &ActionRequest, actor: &str) -> Plan {
    if !choice(&request.action, &["user.create", "user.password", "user.lock", "user.unlock", "user.sudo", "user.delete"]) {
        return Err(ERR_UNKNOWN_ACTION.into());
    }
    let p = |k: &str| request.p(k).to_string();
    if !valid_linux_username(&p("user")) {
        return Err("invalid Debian username (use 1\u{2013}32 lowercase letters, digits, underscores or hyphens; start with a letter or underscore)".into());
    }
    if choice(&request.action, &["user.create", "user.password"]) && !valid_linux_password(&p("password")) {
        return Err("password must be 8\u{2013}512 characters without colon, NUL or newline".into());
    }
    if request.action == "user.create" && !choice(&p("sudo"), &["true", "false"]) || request.action == "user.sudo" && !choice(&p("enabled"), &["true", "false"]) {
        return Err("invalid sudo membership setting".into());
    }
    let accounts = local_accounts()?;
    check_user_target(&accounts, request, actor)?;
    let (app, request, actor) = (app.clone(), request.clone(), actor.to_string());
    Ok(vec![Step::func(&request.action.clone(), move |ctx| async move {
        let result = user_job(&ctx, &request, &actor).await;
        app.audit(&request.action, &format!("actor={actor} target={}", request.p("user")), result.is_ok());
        result
    })])
}

async fn user_job(ctx: &JobCtx, request: &ActionRequest, actor: &str) -> Result<(), String> {
    // Recheck under the job queue's mutation lock, not just at submission time.
    let accounts = local_accounts()?;
    check_user_target(&accounts, request, actor)?;
    let user = request.p("user");
    ctx.out.write_str(&format!("Local Debian account: {user}\n"));
    match request.action.as_str() {
        "user.create" => {
            ctx.exec("", "useradd", &["--create-home", "--shell", "/bin/bash", "--", user]).await?;
            if let Err(e) = ctx.exec(&format!("{user}:{}\n", request.p("password")), "chpasswd", &[]).await {
                ctx.out.write_str("The account was created, but password setup failed. Set its password before using it.\n");
                return Err(e);
            }
            if request.p("sudo") == "true" {
                return ctx.exec("", "usermod", &["--append", "--groups", "sudo", "--", user]).await;
            }
        }
        "user.password" => return ctx.exec(&format!("{user}:{}\n", request.p("password")), "chpasswd", &[]).await,
        "user.lock" => return ctx.exec("", "passwd", &["--lock", "--", user]).await,
        "user.unlock" => return ctx.exec("", "passwd", &["--unlock", "--", user]).await,
        "user.sudo" => {
            if request.p("enabled") == "true" {
                return ctx.exec("", "usermod", &["--append", "--groups", "sudo", "--", user]).await;
            }
            return ctx.exec("", "gpasswd", &["--delete", user, "sudo"]).await;
        }
        // No --remove or --force: home/data is preserved and logged-in users
        // are rejected by Debian's own userdel checks.
        "user.delete" => return ctx.exec("", "userdel", &["--", user]).await,
        _ => {}
    }
    ctx.out.write_str("Account created. The home directory and Debian password are ready.\n");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PASSWD: &str = "root:x:0:0:root:/root:/bin/bash\nuser:x:1000:1000:Device User:/home/user:/bin/bash\nother:x:1001:1001::/home/other:/bin/bash\ndaemon:x:1:1:daemon:/usr/sbin:/usr/sbin/nologin\nnobody:x:65534:65534:nobody:/nonexistent:/usr/sbin/nologin\nbad:x:no:1::/:/bin/sh\n";
    const GROUP: &str = "root:x:0:\nuser:x:1000:\nother:x:1001:\nsudo:x:27:user\ndialout:x:20:user,other\n";

    #[test]
    fn parse_local_accounts() {
        let accounts = parse_accounts(PASSWD, GROUP);
        assert_eq!(accounts.len(), 5);
        for a in &accounts {
            if a.username == "user" {
                assert!(a.sudo && a.editable && a.primary_group == "user" && a.home == "/home/user");
                assert_eq!(a.groups, vec!["dialout", "sudo", "user"]);
            } else if choice(&a.username, &["root", "daemon", "nobody"]) {
                assert!(!a.editable, "system account editable: {}", a.username);
            }
        }
    }

    #[test]
    fn user_target_guards() {
        let accounts = parse_accounts(PASSWD, GROUP);
        let cases = [
            ("user.create", "newuser", "false", true),
            ("user.create", "user", "false", false),
            ("user.password", "other", "", true),
            ("user.password", "user", "", true),
            ("user.delete", "user", "", false),
            ("user.lock", "user", "", false),
            ("user.sudo", "user", "false", false),
            ("user.sudo", "user", "true", true),
            ("user.delete", "other", "", true),
            ("user.password", "missing", "", false),
            ("user.lock", "root", "", false),
            ("user.delete", "daemon", "", false),
            ("user.sudo", "nobody", "true", false),
        ];
        for (action, user, enabled, allowed) in cases {
            let r = ActionRequest::new(action, &[("user", user), ("enabled", enabled)]);
            assert_eq!(check_user_target(&accounts, &r, "user").is_ok(), allowed, "{action} {user}");
        }
        let primary = parse_accounts("other:x:1001:42::/home/other:/bin/bash", "sudo:x:42:");
        let r = ActionRequest::new("user.sudo", &[("user", "other"), ("enabled", "false")]);
        assert!(check_user_target(&primary, &r, "user").is_err(), "allowed removal of primary sudo group");
    }

    #[tokio::test]
    async fn user_credential_validation() {
        let app = crate::test_support::test_app();
        for username in ["", "--root", "user;reboot", "../root", "user\nroot", &"u".repeat(33), "UPPER"] {
            let r = ActionRequest::new("user.create", &[("user", username), ("password", "good-password"), ("sudo", "false")]);
            assert!(user_action(&app, &r, "user").is_err(), "accepted invalid username {username:?}");
        }
        for password in ["short", "1234567\n", "pass:word", "pass\0word", &"p".repeat(513)] {
            assert!(!valid_linux_password(password), "accepted invalid password {password:?}");
        }
        assert!(valid_linux_password("a strong password!"));
        let r = ActionRequest::new("user.create", &[("user", "newuser"), ("password", "good-password"), ("sudo", "yes;reboot")]);
        assert!(user_action(&app, &r, "user").is_err(), "accepted invalid sudo setting");
    }
}
