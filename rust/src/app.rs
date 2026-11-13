//! Shared application state: sessions, login attempts, jobs, monitor samples,
//! the audit log and the pluggable Debian authenticator (auth.go).

use crate::exec::{BoxFuture, Job};
use crate::monitor::Sample;
use crate::speedtest::SpeedtestResult;
use crate::util::{atomic_write, session_key, Time};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub const VERSION: &str = "1.0.0";
/// Sessions last 30 days (cookie MaxAge and server side expiry).
pub const SESSION_TTL_SECS: i64 = 30 * 24 * 3600;

/// Same field names as the Go struct, so `sessions.json` is interchangeable.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Session {
    #[serde(rename = "Username", default)]
    pub username: String,
    #[serde(rename = "CSRF", default)]
    pub csrf: String,
    #[serde(rename = "Expires")]
    pub expires: Time,
}

#[derive(Clone, Copy, Debug)]
pub struct Attempt {
    pub count: u32,
    pub since: Time,
}

#[derive(Debug)]
#[allow(dead_code)] // the messages document the failure; handlers map variants to HTTP statuses
pub enum AuthError {
    /// sshd could not be used (maps to HTTP 503).
    Unavailable(String),
    /// Wrong credentials or account not allowed (maps to HTTP 401).
    Rejected(String),
}

pub type AuthFn = Arc<dyn Fn(String, String) -> BoxFuture<Result<(), AuthError>> + Send + Sync>;

#[derive(Default)]
pub struct Inner {
    pub sessions: HashMap<String, Session>,
    pub attempts: HashMap<String, Attempt>,
    pub jobs: HashMap<String, Job>,
    pub samples: Vec<Sample>,
    pub latest: Option<serde_json::Value>,
    pub last_cpu: Vec<u64>,
    pub last_net: HashMap<String, (u64, u64)>,
    pub last_sample: Option<std::time::Instant>,
    pub speedtest: Option<SpeedtestResult>,
}

pub struct App {
    pub state: PathBuf,
    pub inner: Mutex<Inner>,
    /// Serializes system mutations performed by jobs.
    pub mutation: tokio::sync::Mutex<()>,
    pub authenticate: AuthFn,
    audit_lock: Mutex<()>,
    pub assets: crate::http::Assets,
    #[cfg(test)]
    pub terminal_override: Mutex<Option<crate::terminal::TerminalCommand>>,
}

impl App {
    pub fn new(state: &str) -> Arc<App> {
        let auth: AuthFn = Arc::new(|u, p| Box::pin(async move { crate::linux_auth::authenticate_debian(&u, &p).await }));
        App::with_parts(state, auth, crate::http::Assets::embedded())
    }

    /// Builds the application with a custom authenticator and asset source (tests).
    pub fn with_parts(state: &str, authenticate: AuthFn, assets: crate::http::Assets) -> Arc<App> {
        let app = App {
            state: PathBuf::from(state),
            inner: Mutex::new(Inner::default()),
            mutation: tokio::sync::Mutex::new(()),
            authenticate,
            audit_lock: Mutex::new(()),
            assets,
            #[cfg(test)]
            terminal_override: Mutex::new(None),
        };
        app.load_sessions();
        Arc::new(app)
    }

    pub fn sessions_path(&self) -> PathBuf {
        self.state.join("sessions.json")
    }

    fn load_sessions(&self) {
        if self.state.as_os_str().is_empty() {
            return;
        }
        let Ok(data) = fs::read(self.sessions_path()) else { return };
        let Ok(stored) = serde_json::from_slice::<HashMap<String, Session>>(&data) else { return };
        let now = Time::now();
        let mut inner = self.inner.lock().unwrap();
        for (key, s) in stored {
            if now.is_before(s.expires) {
                inner.sessions.insert(key, s);
            }
        }
    }

    /// Persists the session table; the caller holds the state lock.
    pub fn save_sessions(&self, inner: &Inner) {
        if self.state.as_os_str().is_empty() {
            return;
        }
        let sorted: BTreeMap<&String, &Session> = inner.sessions.iter().collect();
        let result = serde_json::to_vec(&sorted).map_err(|e| e.to_string()).and_then(|d| atomic_write(self.sessions_path(), &d, 0o600).map_err(|e| e.to_string()));
        if let Err(e) = result {
            eprintln!("saving sessions: {e}");
        }
    }

    /// Looks up the session for a cookie token, expiring stale entries.
    pub fn session_for_token(&self, token: &str) -> Option<Session> {
        let key = session_key(token);
        let mut inner = self.inner.lock().unwrap();
        let s = inner.sessions.get(&key)?.clone();
        if Time::now().is_before(s.expires) {
            return Some(s);
        }
        inner.sessions.remove(&key);
        self.save_sessions(&inner);
        None
    }

    /// Appends a JSON line to `audit.jsonl` (rotated to `.1` above 2 MiB).
    pub fn audit(&self, action: &str, detail: &str, success: bool) {
        let record = serde_json::json!({"time": Time::now().utc_rfc3339_nano(), "action": action, "detail": detail, "success": success});
        let _g = self.audit_lock.lock().unwrap();
        let path = self.state.join("audit.jsonl");
        if let Ok(m) = fs::metadata(&path) {
            if m.len() > 2 << 20 {
                let mut backup = path.clone().into_os_string();
                backup.push(".1");
                let _ = fs::rename(&path, backup);
            }
        }
        use std::os::unix::fs::OpenOptionsExt;
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).mode(0o600).open(&path) {
            let _ = writeln!(f, "{record}");
        }
    }
}
