//! Login, session and logout endpoints (auth.go).

use crate::app::{App, Attempt, AuthError, Session, SESSION_TTL_SECS, VERSION};
use crate::http::{fail, respond, set_header, Resp, Rq};
use crate::util::{random_token, session_key, Time};
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LoginInput {
    #[serde(default, alias = "Username")]
    username: String,
    #[serde(default, alias = "Password")]
    password: String,
}

fn cookie_header(value: &str, max_age: i64, secure: bool) -> String {
    let mut c = format!("openstick_session={value}; Path=/; Max-Age={max_age}; HttpOnly");
    if secure {
        c.push_str("; Secure");
    }
    c.push_str("; SameSite=Strict");
    c
}

const WINDOW_SECS: i64 = 15 * 60;

pub async fn login(app: &Arc<App>, mut rq: Rq) -> Resp {
    let input: LoginInput = match rq.decode(4096).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    if input.username.len() > 32 || input.password.len() > 512 {
        return fail(400, "Invalid credential length");
    }
    let ip = rq.remote_ip.clone();
    let now = Time::now();
    {
        let mut inner = app.inner.lock().unwrap();
        let mut entry = inner.attempts.get(&ip).copied().unwrap_or(Attempt { count: 0, since: Time::default() });
        if now.secs - entry.since.secs > WINDOW_SECS {
            entry = Attempt { count: 0, since: now };
        }
        if entry.count >= 8 {
            return fail(429, "Too many attempts. Try again in 15 minutes.");
        }
        entry.count += 1;
        inner.attempts.insert(ip.clone(), entry);
    }
    if let Err(err) = (app.authenticate)(input.username.clone(), input.password.clone()).await {
        app.audit("login.failed", &format!("{ip} user={}", input.username), false);
        return match err {
            AuthError::Unavailable(_) => fail(503, "Debian authentication is unavailable. Check the local SSH service and console journal."),
            AuthError::Rejected(_) => fail(401, "Incorrect Debian credentials, expired/locked account, or account lacks root-shell privileges"),
        };
    }
    let token = random_token(32);
    let session = Session { username: input.username.clone(), csrf: random_token(24), expires: now.add_secs(SESSION_TTL_SECS) };
    {
        let mut inner = app.inner.lock().unwrap();
        inner.sessions.retain(|_, v| now <= v.expires);
        inner.attempts.retain(|_, v| now.secs - v.since.secs <= WINDOW_SECS);
        inner.sessions.insert(session_key(&token), session.clone());
        app.save_sessions(&inner);
        inner.attempts.remove(&ip);
    }
    app.audit("login", &format!("{ip} user={}", session.username), true);
    let mut resp = respond(&json!({"authenticated": true, "username": session.username, "csrf": session.csrf, "version": VERSION, "auth": "debian-ssh-pam"}));
    set_header(&mut resp, "set-cookie", &cookie_header(&token, SESSION_TTL_SECS, rq.tls));
    resp
}

pub async fn session_info(app: &Arc<App>, rq: Rq) -> Resp {
    let s = rq.cookie("openstick_session").and_then(|t| app.session_for_token(&t));
    let ok = s.is_some();
    let s = s.unwrap_or_default();
    respond(&json!({"authenticated": ok, "username": s.username, "csrf": s.csrf, "version": VERSION, "auth": "debian-ssh-pam"}))
}

pub async fn logout(app: &Arc<App>, rq: Rq) -> Resp {
    if let Some(token) = rq.cookie("openstick_session") {
        let mut inner = app.inner.lock().unwrap();
        inner.sessions.remove(&session_key(&token));
        app.save_sessions(&inner);
    }
    let mut resp = respond(&json!({"ok": true}));
    set_header(&mut resp, "set-cookie", &cookie_header("", 0, rq.tls));
    resp
}
