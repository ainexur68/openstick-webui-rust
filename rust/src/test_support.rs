//! Shared helpers for unit tests.

use crate::app::{App, AuthError};
use crate::http::{handle_request, Assets, Rq};
use std::sync::Arc;

/// App with a temp state dir, a fake Debian authenticator and a one file asset set.
pub fn test_app() -> Arc<App> {
    let dir = tempfile::tempdir().unwrap().keep();
    test_app_in(dir.to_str().unwrap())
}

pub fn test_app_in(state: &str) -> Arc<App> {
    let auth: crate::app::AuthFn = Arc::new(|u, p| {
        Box::pin(async move {
            if u == "user" && p == "test-debian-password" {
                Ok(())
            } else {
                Err(AuthError::Rejected("Debian rejected credentials".into()))
            }
        })
    });
    App::with_parts(state, auth, Assets::from_files(vec![("index.html", "console")]))
}

/// Logs in as the test user; returns the `Cookie` header value and the CSRF token.
pub async fn login(app: &Arc<App>) -> (String, String) {
    let rq = Rq::test("POST", "/api/login", br#"{"username":"user","password":"test-debian-password"}"#);
    let resp = handle_request(app, rq).await;
    assert_eq!(resp.status().as_u16(), 200, "login failed");
    let cookie = resp.headers().get("set-cookie").unwrap().to_str().unwrap().split(';').next().unwrap().to_string();
    let body = http_body_util::BodyExt::collect(resp.into_body()).await.unwrap().to_bytes();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert!(json["username"] == "user" && json["auth"] == "debian-ssh-pam", "Debian account identity not returned");
    (cookie, json["csrf"].as_str().unwrap().to_string())
}

pub async fn wait_job(app: &Arc<App>, id: &str) -> String {
    let mut rx = {
        let inner = app.inner.lock().unwrap();
        inner.jobs.get(id).unwrap().done.subscribe()
    };
    tokio::time::timeout(std::time::Duration::from_secs(5), rx.wait_for(|v| *v)).await.expect("job did not complete").unwrap();
    let inner = app.inner.lock().unwrap();
    inner.jobs.get(id).unwrap().status.clone()
}
