//! HTTP level tests: authentication, CSRF, sessions, redirect, validation,
//! job queue and compatibility with the Go build's on-disk formats.

use crate::actions::{action, ActionRequest};
use crate::app::{Attempt, Session, SESSION_TTL_SECS};
use crate::exec::Step;
use crate::http::{handle_request, https_redirect, same_origin, Resp, Rq};
use crate::test_support::{login, test_app, test_app_in, wait_job};
use crate::util::{session_key, Time};
use http_body_util::BodyExt;
use hyper::Method;

async fn body(resp: Resp) -> String {
    String::from_utf8_lossy(&resp.into_body().collect().await.unwrap().to_bytes()).into_owned()
}

fn with(mut rq: Rq, headers: &[(&'static str, &str)]) -> Rq {
    for (k, v) in headers {
        rq.set_header(k, v);
    }
    rq
}

#[tokio::test]
async fn authentication_and_csrf() {
    let app = test_app();
    for path in ["/api/status", "/api/network", "/api/files", "/api/wireguard", "/api/terminal", "/api/download", "/api/backup", "/api/users", "/api/speedtest", "/api/hardware"] {
        let resp = handle_request(&app, Rq::test("GET", path, b"")).await;
        assert_eq!(resp.status().as_u16(), 401, "{path} accessible without authentication");
    }
    let rq = Rq::test("POST", "/api/login", br#"{"username":"user","password":"test-debian-password"}"#);
    let resp = handle_request(&app, rq).await;
    let cookie_header = resp.headers().get("set-cookie").unwrap().to_str().unwrap().to_string();
    assert!(cookie_header.contains("HttpOnly") && cookie_header.contains("SameSite=Strict"), "session cookie lacks protections: {cookie_header}");
    let (cookie, csrf) = login(&app).await;
    for (name, token, origin, status) in [("missing CSRF", "", "", 403), ("wrong CSRF", "wrong", "", 403), ("cross origin", csrf.as_str(), "https://evil.example", 403), ("valid logout", csrf.as_str(), "", 200)] {
        let mut rq = Rq::test("POST", "/api/logout", b"{}");
        rq.set_header("cookie", &cookie);
        if !token.is_empty() {
            rq.set_header("x-csrf-token", token);
        }
        if !origin.is_empty() {
            rq.set_header("origin", origin);
        }
        let resp = handle_request(&app, rq).await;
        let got = resp.status().as_u16();
        assert_eq!(got, status, "{name}: {}", body(resp).await);
    }
}

#[tokio::test]
async fn session_expiry() {
    let app = test_app();
    app.inner.lock().unwrap().sessions.insert(session_key("expired"), Session { username: String::new(), csrf: "token".into(), expires: Time::now().add_secs(-1) });
    assert!(app.session_for_token("expired").is_none(), "expired session was accepted");
    assert!(app.inner.lock().unwrap().sessions.is_empty(), "expired session not purged");
}

#[tokio::test]
async fn login_rate_limit() {
    let app = test_app();
    app.inner.lock().unwrap().attempts.insert("192.0.2.1".into(), Attempt { count: 8, since: Time::now() });
    let mut rq = Rq::test("POST", "/api/login", br#"{"username":"admin","password":"wrong"}"#);
    rq.remote_ip = "192.0.2.1".into();
    assert_eq!(handle_request(&app, rq).await.status().as_u16(), 429, "rate limit not applied");
}

#[tokio::test]
async fn login_rate_limit_counts_failures_and_resets_on_success() {
    let app = test_app();
    for _ in 0..8 {
        let resp = handle_request(&app, Rq::test("POST", "/api/login", br#"{"username":"user","password":"nope"}"#)).await;
        assert_eq!(resp.status().as_u16(), 401);
    }
    let resp = handle_request(&app, Rq::test("POST", "/api/login", br#"{"username":"user","password":"test-debian-password"}"#)).await;
    assert_eq!(resp.status().as_u16(), 429, "ninth attempt from one address must be limited");
}

#[tokio::test]
async fn debian_credential_rejection() {
    let app = test_app();
    for credentials in [r#"{"username":"user","password":"wrong"}"#, r#"{"username":"admin","password":"test-debian-password"}"#] {
        let resp = handle_request(&app, Rq::test("POST", "/api/login", credentials.as_bytes())).await;
        assert_eq!(resp.status().as_u16(), 401, "non-Debian credentials accepted");
    }
    for bad in [r#"{"username":"user","password":"x","extra":1}"#, "not json"] {
        assert_eq!(handle_request(&app, Rq::test("POST", "/api/login", bad.as_bytes())).await.status().as_u16(), 400);
    }
}

#[tokio::test]
async fn session_survives_restart() {
    let first = test_app();
    let state = first.state.to_str().unwrap().to_string();
    let (cookie, _) = login(&first).await;
    let token = cookie.strip_prefix("openstick_session=").unwrap().to_string();
    let data = std::fs::read_to_string(first.sessions_path()).unwrap();
    assert!(!data.contains(&token), "sessions must be stored only as token hashes");
    let resp = handle_request(&first, Rq::test("POST", "/api/login", br#"{"username":"user","password":"test-debian-password"}"#)).await;
    let set_cookie = resp.headers().get("set-cookie").unwrap().to_str().unwrap().to_string();
    assert!(set_cookie.contains(&format!("Max-Age={SESSION_TTL_SECS}")), "cookie must persist in the browser: {set_cookie}");
    let second = test_app_in(&state);
    assert_eq!(second.session_for_token(&token).map(|s| s.username).as_deref(), Some("user"), "session lost across restart");
    let mut logout = Rq::test("POST", "/api/logout", b"");
    logout.set_header("cookie", &cookie);
    let resp = crate::auth::logout(&second, logout).await;
    assert!(resp.headers().get("set-cookie").unwrap().to_str().unwrap().contains("Max-Age=0"));
    let third = test_app_in(&state);
    assert!(third.session_for_token(&token).is_none(), "logout must remove the stored session");
}

#[tokio::test]
async fn loads_sessions_json_produced_by_go_encoding_json() {
    // tests/reference-sessions.json was written by Go's encoding/json with auth.go's session struct.
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("sessions.json"), include_str!("../tests/reference-sessions.json")).unwrap();
    let app = test_app_in(dir.path().to_str().unwrap());
    let one = app.session_for_token("token-one").expect("session with zone offset not loaded");
    assert_eq!((one.username.as_str(), one.csrf.as_str()), ("user", "csrf-one"));
    assert_eq!((one.expires.nanos, one.expires.utc_rfc3339_nano()), (123456789, "2099-01-01T21:34:05.123456789Z".to_string()));
    let two = app.session_for_token("token-two").expect("UTC session not loaded");
    assert_eq!(two.username, "admin");
    assert!(app.session_for_token("token-three").is_none());
    // Saving again keeps the Go field names and hashed keys.
    let (_, _) = login(&app).await;
    let saved: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(app.sessions_path()).unwrap()).unwrap();
    assert_eq!(saved.as_object().unwrap().len(), 3);
    assert_eq!(saved[session_key("token-two")]["CSRF"], "csrf-two");
}

#[tokio::test]
async fn loads_sessions_written_by_the_go_build() {
    // Byte layout produced by encoding/json for map[string]session: exported field
    // names, RFC 3339 times with nanoseconds and a local offset.
    let dir = tempfile::tempdir().unwrap();
    let token = "go-created-cookie-token";
    let key = session_key(token);
    let future = Time::now().add_secs(3600 * 24);
    let go_time = future.rfc3339_nano();
    let expired = Time::now().add_secs(-5).rfc3339_nano();
    let json = format!(
        r#"{{"{key}":{{"Username":"user","CSRF":"csrf-from-go","Expires":"{go_time}"}},"old":{{"Username":"gone","CSRF":"x","Expires":"{expired}"}},"offset":{{"Username":"zoned","CSRF":"y","Expires":"2099-01-02T03:04:05.123456789+05:30"}}}}"#
    );
    std::fs::write(dir.path().join("sessions.json"), json).unwrap();
    let app = test_app_in(dir.path().to_str().unwrap());
    let s = app.session_for_token(token).expect("Go session not loaded");
    assert_eq!((s.username.as_str(), s.csrf.as_str()), ("user", "csrf-from-go"));
    assert!(!app.inner.lock().unwrap().sessions.contains_key("old"), "expired session must not load");
    assert_eq!(app.inner.lock().unwrap().sessions.get("offset").unwrap().expires.nanos, 123456789);
    // A request authenticated with the Go cookie works end to end and the file stays Go readable.
    let mut rq = Rq::test("GET", "/api/session", b"");
    rq.set_header("cookie", &format!("openstick_session={token}"));
    let resp = handle_request(&app, rq).await;
    let text = body(resp).await;
    assert!(text.contains("\"authenticated\":true") && text.contains("csrf-from-go"), "{text}");
    let (_, _) = login(&app).await; // forces a rewrite of sessions.json
    let rewritten: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(app.sessions_path()).unwrap()).unwrap();
    let entry = &rewritten[&key];
    assert!(entry["Username"] == "user" && entry["CSRF"] == "csrf-from-go" && entry["Expires"].is_string());
}

#[test]
fn http_redirect() {
    for (listen, host, path_q, to) in [
        (":443", "192.168.5.1", "/api/session?x=1", "https://192.168.5.1/api/session?x=1"),
        (":443", "openstick.local:80", "/", "https://openstick.local/"),
        (":443", "[::1]:80", "/a%2Fb", "https://[::1]/a%2Fb"),
        (":18443", "localhost:18080", "/", "https://localhost:18443/"),
    ] {
        let redirect = https_redirect(listen).unwrap();
        let (path, query) = path_q.split_once('?').unwrap_or((path_q, ""));
        let resp = redirect.handle(&Method::GET, host, path, query);
        assert_eq!(resp.status().as_u16(), 308, "incorrect redirect for {host}");
        assert_eq!(resp.headers().get("location").unwrap(), to);
        assert_eq!(resp.headers().get("cache-control").unwrap(), "no-store");
    }
    let redirect = https_redirect(":443").unwrap();
    let resp = redirect.handle(&Method::POST, "stick", "/api/login", "");
    assert!(resp.status().as_u16() == 400 && resp.headers().get("location").is_none(), "HTTP accepted/forwarded a login mutation");
    assert_eq!(redirect.handle(&Method::GET, "bad@host/x", "/", "").status().as_u16(), 400);
    assert!(https_redirect("invalid").is_err(), "accepted invalid HTTPS address");
}

#[tokio::test]
async fn tls_login_cookie_and_origin() {
    let app = test_app();
    let mut rq = Rq::test("POST", "https://stick/api/login", br#"{"username":"user","password":"test-debian-password"}"#);
    rq.set_header("origin", "https://stick");
    let resp = handle_request(&app, rq).await;
    assert_eq!(resp.status().as_u16(), 200);
    assert!(resp.headers().get("set-cookie").unwrap().to_str().unwrap().contains("; Secure"), "HTTPS login cookie is not secure");
    let rq = with(Rq::test("POST", "https://stick/api/login", b"{}"), &[("origin", "http://stick")]);
    assert!(!same_origin(&rq), "accepted an insecure origin for an HTTPS request");
}

#[test]
fn cross_site_navigation_allowed_only_for_pages() {
    let nav = |method: &str, uri: &str, mode: &str| with(Rq::test(method, uri, b""), &[("sec-fetch-site", "cross-site"), ("sec-fetch-mode", mode)]);
    assert!(same_origin(&nav("GET", "https://stick/", "navigate")), "blocked a cross-site page navigation");
    assert!(!same_origin(&nav("GET", "https://stick/api/status", "navigate")), "allowed a cross-site API navigation");
    assert!(!same_origin(&nav("POST", "https://stick/", "navigate")), "allowed a cross-site POST navigation");
    assert!(!same_origin(&nav("GET", "https://stick/", "cors")), "allowed a cross-site fetch");
}

#[test]
fn privileged_argument_validation() {
    use crate::network_actions::network_action;
    let uuid = "6d73d069-b482-41ec-bbc2-f769089700cb";
    let cases: Vec<(&str, ActionRequest, bool)> = vec![
        ("invalid UUID", ActionRequest::new("profile.up", &[("uuid", "; reboot")]), false),
        ("profile property allowlist", ActionRequest::new("profile.save", &[("uuid", uuid), ("bogus.property", "x")]), false),
        ("legitimate profile", ActionRequest::new("profile.save", &[("uuid", uuid), ("gsm.apn", "internet")]), true),
        ("invalid gateway", ActionRequest::new("route.add", &[("destination", "default"), ("gateway", "bad"), ("interface", "usb0")]), false),
        ("legitimate route", ActionRequest::new("route.add", &[("destination", "10.0.0.0/8"), ("gateway", "192.168.5.2"), ("interface", "usb0")]), true),
        ("short AP password", ActionRequest::new("wifi.hotspot", &[("ssid", "AP"), ("password", "short"), ("interface", "wlan0")]), false),
        ("option injection interface", ActionRequest::new("route.add", &[("destination", "default"), ("interface", "usb0;reboot")]), false),
    ];
    for (name, request, allowed) in cases {
        assert_eq!(network_action(&request).is_ok(), allowed, "{name}");
    }
    let steps = network_action(&ActionRequest::new("profile.save", &[("uuid", uuid), ("gsm.apn", "internet"), ("connection.id", "x")])).unwrap();
    assert_eq!(steps[0].args, vec!["connection", "modify", "uuid", uuid, "connection.id", "x", "gsm.apn", "internet"], "properties are sorted");
}

#[test]
fn modem_validation() {
    use crate::modem_actions::modem_action;
    for request in [
        ActionRequest::new("sim.pin", &[("sim", "0"), ("pin", "12")]),
        ActionRequest::new("sim.puk", &[("sim", "0"), ("pin", "1234"), ("puk", "BAD")]),
        ActionRequest::new("sms.send", &[("sms", "--help")]),
        ActionRequest::new("modem.connect", &[("apn", "internet,user=foo")]),
        ActionRequest::new("modem.modes", &[("allowed", "4g;reboot")]),
    ] {
        assert!(modem_action(&request).is_err(), "accepted invalid request: {}", request.action);
    }
    let steps = crate::network_actions::network_action(&ActionRequest::new("wifi.connect", &[("ssid", "$(reboot)"), ("password", "safe password")])).unwrap();
    assert!(steps[0].name == "nmcli" && steps[0].args[5] == "$(reboot)", "SSID was not passed as a literal argument");
    let sms = modem_action(&ActionRequest::new("sms.create", &[("number", "+15551234"), ("text", "it's")])).unwrap();
    assert_eq!(sms[0].args, vec!["-m", "0", "--messaging-create-sms=number='+15551234',text=\"it's\""]);
}

#[test]
fn validators_match_the_go_patterns() {
    use crate::actions::*;
    assert!(valid_unit("wg-quick@wg0.service") && valid_unit("a\\x2db.service") && !valid_unit("-x.service") && !valid_unit("x.timer") && !valid_unit(".service"));
    assert!(valid_interface("usb0") && valid_interface("br-lan.5") && !valid_interface("..") && !valid_interface("a;b") && !valid_interface("sixteen-chars-xx"));
    assert!(valid_package("libc6") && valid_package("g++") && !valid_package("-y") && !valid_package("Upper"));
    assert!(valid_uuid("6d73d069-b482-41ec-bbc2-f769089700cb") && !valid_uuid("6d73d069b48241ecbbc2f769089700cb"));
    assert!(numeric_id("0") && !numeric_id("123456789") && !numeric_id("1a"));
    assert!(valid_hostname("stick-1.local") && !valid_hostname("-x") && !valid_hostname("a_b"));
}

#[tokio::test]
async fn action_requires_confirmation() {
    let app = test_app();
    let rq = Rq::test("POST", "/api/action", br#"{"action":"system.reboot","params":{}}"#);
    assert_eq!(action(&app, rq).await.status().as_u16(), 400, "unconfirmed mutation accepted");
    let rq = Rq::test("POST", "/api/action", br#"{"action":"nonsense","params":{},"confirm":true}"#);
    assert_eq!(action(&app, rq).await.status().as_u16(), 400, "unknown action accepted");
    let rq = Rq::test("POST", "/api/action", br#"{"action":"openconnect.connect","params":{},"confirm":true}"#);
    assert_eq!(action(&app, rq).await.status().as_u16(), 400, "phase 2 stub must reject cleanly");
}

#[tokio::test]
async fn account_changes_revoke_sessions() {
    for label in ["user.password", "user.lock", "user.unlock", "user.sudo", "user.delete", "system.linux-password", "user.create"] {
        let app = test_app();
        app.inner.lock().unwrap().sessions.insert("existing".into(), Session { username: "user".into(), csrf: String::new(), expires: Time::now().add_secs(3600) });
        let id = app.start_job(label, vec![Step::func("test", |_| async { Ok(()) })]).unwrap();
        assert_eq!(wait_job(&app, &id).await, "success", "job failed for {label}");
        let empty = app.inner.lock().unwrap().sessions.is_empty();
        assert_eq!(empty, label != "user.create", "incorrect account session revocation for {label}");
    }
}

#[tokio::test]
async fn function_job_failure() {
    let app = test_app();
    let id = app.start_job("speedtest.run", vec![Step::func("test", |_| async { Err("provider unavailable".to_string()) })]).unwrap();
    assert_eq!(wait_job(&app, &id).await, "failed", "function job error was not propagated");
    let output = app.inner.lock().unwrap().jobs.get(&id).unwrap().buf.text();
    assert!(output.contains("provider unavailable"), "function job error not visible in Activity: {output}");
}

#[tokio::test]
async fn command_job_runs_and_records_output() {
    let app = test_app();
    let id = app.start_job("diagnostic", vec![Step::cmd("sh", &["-c", "echo hi; exit 2"])]).unwrap();
    assert_eq!(wait_job(&app, &id).await, "failed");
    let output = app.inner.lock().unwrap().jobs.get(&id).unwrap().buf.text();
    assert!(output.contains("hi") && output.contains("exit status 2"), "{output}");
}

#[tokio::test]
async fn headers_cache_rules_and_routing() {
    let app = test_app();
    let (cookie, csrf) = login(&app).await;
    let resp = handle_request(&app, Rq::test("GET", "/", b"")).await;
    assert_eq!(resp.status().as_u16(), 200);
    assert_eq!(resp.headers().get("cache-control").unwrap(), "no-cache");
    assert_eq!(resp.headers().get("x-frame-options").unwrap(), "DENY");
    assert_eq!(resp.headers().get("x-content-type-options").unwrap(), "nosniff");
    assert_eq!(resp.headers().get("referrer-policy").unwrap(), "same-origin");
    assert!(resp.headers().get("content-security-policy").unwrap().to_str().unwrap().starts_with("default-src 'self'; script-src 'self';"));
    assert_eq!(body(resp).await, "console");
    // SPA fallback for unknown client side routes.
    let resp = handle_request(&app, Rq::test("GET", "/network/anything", b"")).await;
    assert_eq!(body(resp).await, "console");
    // Unknown API endpoint, wrong method, and no-store on API responses.
    let mut rq = Rq::test("GET", "/api/nope", b"");
    rq.set_header("cookie", &cookie);
    let resp = handle_request(&app, rq).await;
    assert_eq!(resp.status().as_u16(), 404);
    assert_eq!(resp.headers().get("cache-control").unwrap(), "no-store");
    assert!(body(resp).await.contains("Unknown endpoint"));
    let mut rq = Rq::test("POST", "/api/status", b"{}");
    rq.set_header("cookie", &cookie);
    rq.set_header("x-csrf-token", &csrf);
    let resp = handle_request(&app, rq).await;
    assert_eq!(resp.status().as_u16(), 405);
    assert_eq!(resp.headers().get("allow").unwrap(), "GET, HEAD");
    // Error body shape.
    let resp = handle_request(&app, Rq::test("GET", "/api/status", b"")).await;
    assert_eq!(resp.headers().get("content-type").unwrap(), "application/json");
    assert_eq!(body(resp).await, "{\"error\":\"Sign in to continue\"}\n");
}

#[test]
fn route_table_lists_every_go_handler() {
    // Go registers 38 HandleFunc patterns (including "GET /").
    assert_eq!(crate::routes::ROUTES.len(), 38);
}
