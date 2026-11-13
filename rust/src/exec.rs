//! Command execution and the serialized background job queue (exec.go).

use crate::app::{App, Session};
use crate::util::{random_token, Time};
use serde::Serialize;
use std::collections::HashMap;
use std::future::Future;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::pin::Pin;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::AsyncReadExt;
use tokio::sync::watch;

pub type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send>>;

pub const PATH_ENV: &str = "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin";

// ---------------------------------------------------------------------------
// Cancellation (Go context.Context equivalent)
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct Cancel {
    tx: Arc<watch::Sender<bool>>,
}

impl Default for Cancel {
    fn default() -> Self {
        Self::new()
    }
}

impl Cancel {
    pub fn new() -> Cancel {
        Cancel { tx: Arc::new(watch::channel(false).0) }
    }
    pub fn cancel(&self) {
        self.tx.send_replace(true);
    }
    pub fn is_cancelled(&self) -> bool {
        *self.tx.borrow()
    }
    pub async fn cancelled(&self) {
        let mut rx = self.tx.subscribe();
        let _ = rx.wait_for(|v| *v).await;
    }
}

// ---------------------------------------------------------------------------
// Capped output buffer (cappedBuffer)
// ---------------------------------------------------------------------------

/// Thread safe buffer that keeps only the newest `limit` bytes.
#[derive(Clone)]
pub struct Out {
    inner: Arc<Mutex<(Vec<u8>, usize)>>,
}

impl Out {
    pub fn new(limit: usize) -> Out {
        Out { inner: Arc::new(Mutex::new((Vec::new(), limit))) }
    }
    pub fn write(&self, data: &[u8]) {
        let mut g = self.inner.lock().unwrap();
        g.0.extend_from_slice(data);
        if g.0.len() > g.1 {
            let cut = g.0.len() - g.1;
            g.0.drain(..cut);
        }
    }
    pub fn write_str(&self, s: &str) {
        self.write(s.as_bytes());
    }
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.inner.lock().unwrap().0).into_owned()
    }
}

// ---------------------------------------------------------------------------
// One-shot commands
// ---------------------------------------------------------------------------

/// Go style description of a process exit.
fn exit_text(status: std::process::ExitStatus) -> String {
    use std::os::unix::process::ExitStatusExt;
    if let Some(sig) = status.signal() {
        let name = match sig {
            1 => "hangup",
            2 => "interrupt",
            3 => "quit",
            6 => "aborted",
            9 => "killed",
            11 => "segmentation fault",
            13 => "broken pipe",
            14 => "alarm clock",
            15 => "terminated",
            _ => "unknown signal",
        };
        return format!("signal: {name}");
    }
    format!("exit status {}", status.code().unwrap_or(-1))
}

fn spawn_error(name: &str, e: &io::Error) -> String {
    if e.kind() == io::ErrorKind::NotFound {
        format!("exec: \"{name}\": executable file not found in $PATH")
    } else {
        format!("fork/exec {name}: {}", crate::util::os_msg(e))
    }
}

fn make_pipe() -> io::Result<(OwnedFd, OwnedFd)> {
    let mut fds = [0 as libc::c_int; 2];
    // SAFETY: fds is a valid 2 element array.
    if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) } != 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: both descriptors were just created and are owned here.
    let (r, w) = unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) };
    // Only the read side is non-blocking; the child must see a blocking pipe.
    // SAFETY: plain fcntl on an owned descriptor.
    unsafe {
        let fl = libc::fcntl(r.as_raw_fd(), libc::F_GETFL);
        libc::fcntl(r.as_raw_fd(), libc::F_SETFL, fl | libc::O_NONBLOCK);
    }
    Ok((r, w))
}

fn base_env(cmd: &mut tokio::process::Command, extra: &[(&str, &str)]) {
    for (k, v) in extra {
        cmd.env(k, v);
    }
}

/// `command(ctx, input, name, args...)`: combined stdout+stderr (4 MiB cap),
/// optional stdin, cancellation and optional deadline.
pub async fn command(cancel: &Cancel, deadline: Option<Duration>, input: &str, name: &str, args: &[&str]) -> (String, Result<(), String>) {
    let out = Out::new(4 << 20);
    let (rd, wr) = match make_pipe() {
        Ok(p) => p,
        Err(e) => return (String::new(), Err(e.to_string())),
    };
    let wr2 = match wr.try_clone() {
        Ok(w) => w,
        Err(e) => return (String::new(), Err(e.to_string())),
    };
    let mut cmd = tokio::process::Command::new(name);
    cmd.args(args);
    base_env(&mut cmd, &[("LC_ALL", "C"), ("LANG", "C"), ("PATH", PATH_ENV), ("SYSTEMD_PAGER", "cat"), ("DEBIAN_FRONTEND", "noninteractive")]);
    cmd.stdout(Stdio::from(wr)).stderr(Stdio::from(wr2));
    cmd.stdin(if input.is_empty() { Stdio::null() } else { Stdio::piped() });
    cmd.kill_on_drop(true);
    let spawned = cmd.spawn();
    drop(cmd);
    let mut child = match spawned {
        Ok(c) => c,
        Err(e) => return (String::new(), Err(spawn_error(name, &e))),
    };
    let mut reader = match tokio::net::unix::pipe::Receiver::from_owned_fd(rd) {
        Ok(r) => r,
        Err(e) => return (String::new(), Err(e.to_string())),
    };
    if let Some(mut stdin) = child.stdin.take() {
        let data = input.as_bytes().to_vec();
        tokio::spawn(async move {
            use tokio::io::AsyncWriteExt;
            let _ = stdin.write_all(&data).await;
        });
    }
    let sink = out.clone();
    let reading = async move {
        let mut buf = [0u8; 8192];
        loop {
            match reader.read(&mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(n) => sink.write(&buf[..n]),
            }
        }
    };
    tokio::pin!(reading);
    let timeout = async {
        match deadline {
            Some(d) => tokio::time::sleep(d).await,
            None => std::future::pending::<()>().await,
        }
    };
    let mut reason: Option<&str> = None;
    let mut reading_done = false;
    let status;
    tokio::select! {
        r = child.wait() => { status = r; }
        _ = &mut reading => { reading_done = true; status = child.wait().await; }
        _ = cancel.cancelled() => { reason = Some("context canceled"); let _ = child.start_kill(); status = child.wait().await; }
        _ = timeout => { reason = Some("context deadline exceeded"); let _ = child.start_kill(); status = child.wait().await; }
    }
    if !reading_done {
        // Drain what is buffered; stop waiting if a daemonized grandchild keeps the pipe open.
        let _ = tokio::time::timeout(Duration::from_secs(2), &mut reading).await;
    }
    let text = out.text();
    if let Some(r) = reason {
        return (text, Err(r.into()));
    }
    match status {
        Ok(s) if s.success() => (text, Ok(())),
        Ok(s) => (text, Err(exit_text(s))),
        Err(e) => (text, Err(e.to_string())),
    }
}

/// `run`: 20 second limit.
pub async fn run(name: &str, args: &[&str]) -> (String, Result<(), String>) {
    command(&Cancel::new(), Some(Duration::from_secs(20)), "", name, args).await
}

/// `output`: trimmed combined output, errors ignored.
pub async fn output(name: &str, args: &[&str]) -> String {
    run(name, args).await.0.trim().to_string()
}

/// `jsonOutput`: parsed JSON of a command, `null` when unparsable.
pub async fn json_output(name: &str, args: &[&str]) -> serde_json::Value {
    serde_json::from_str(&output(name, args).await).unwrap_or(serde_json::Value::Null)
}

// ---------------------------------------------------------------------------
// Jobs
// ---------------------------------------------------------------------------

/// Handed to function steps: cancellation plus the job log.
#[derive(Clone)]
pub struct JobCtx {
    pub cancel: Cancel,
    pub out: Out,
}

impl JobCtx {
    /// Runs a command inside a function step, mirroring its output into the log.
    pub async fn exec(&self, input: &str, name: &str, args: &[&str]) -> Result<(), String> {
        let (text, res) = command(&self.cancel, None, input, name, args).await;
        self.out.write_str(&text);
        res
    }
}

pub type RunFn = Box<dyn FnOnce(JobCtx) -> BoxFuture<Result<(), String>> + Send>;

/// One unit of work in a job: either an executable with arguments or a function.
pub struct Step {
    pub name: String,
    pub args: Vec<String>,
    pub input: String,
    pub run: Option<RunFn>,
}

impl Step {
    pub fn cmd(name: &str, args: &[&str]) -> Step {
        Step { name: name.into(), args: args.iter().map(|s| s.to_string()).collect(), input: String::new(), run: None }
    }
    pub fn cmd_owned(name: &str, args: Vec<String>) -> Step {
        Step { name: name.into(), args, input: String::new(), run: None }
    }
    pub fn cmd_input(name: &str, args: &[&str], input: String) -> Step {
        Step { name: name.into(), args: args.iter().map(|s| s.to_string()).collect(), input, run: None }
    }
    pub fn func<F, Fut>(name: &str, f: F) -> Step
    where
        F: FnOnce(JobCtx) -> Fut + Send + 'static,
        Fut: Future<Output = Result<(), String>> + Send + 'static,
    {
        Step { name: name.into(), args: vec![], input: String::new(), run: Some(Box::new(move |c| Box::pin(f(c)))) }
    }
}

pub struct Job {
    pub id: String,
    pub label: String,
    pub started: Time,
    pub finished: Option<Time>,
    pub status: String,
    pub buf: Out,
    pub cancel: Cancel,
    pub done: watch::Sender<bool>,
}

/// JSON shape of `GET /api/jobs` entries.
#[derive(Serialize)]
pub struct JobView {
    pub id: String,
    pub label: String,
    pub started: Time,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub finished: Option<Time>,
    pub status: String,
    pub output: String,
}

impl App {
    /// Queues `steps` as a serialized background job and returns its id.
    pub fn start_job(self: &Arc<Self>, label: &str, steps: Vec<Step>) -> Result<String, String> {
        let cancel = Cancel::new();
        let id = random_token(9);
        let job = Job {
            id: id.clone(),
            label: label.to_string(),
            started: Time::now(),
            finished: None,
            status: "running".into(),
            buf: Out::new(512 << 10),
            cancel: cancel.clone(),
            done: watch::channel(false).0,
        };
        let buf = job.buf.clone();
        {
            let mut inner = self.inner.lock().unwrap();
            let mut active = 0;
            for existing in inner.jobs.values() {
                if existing.status == "running" {
                    active += 1;
                    if label == "speedtest.run" && existing.label == label {
                        return Err("a speed test is already queued or running".into());
                    }
                }
            }
            if active >= 8 {
                return Err("the operation queue is full; wait for current jobs to finish".into());
            }
            if inner.jobs.len() >= 40 {
                if let Some(k) = inner.jobs.iter().find(|(_, v)| v.status != "running").map(|(k, _)| k.clone()) {
                    inner.jobs.remove(&k);
                }
            }
            inner.jobs.insert(id.clone(), job);
        }
        let app = self.clone();
        let label = label.to_string();
        let job_id = id.clone();
        tokio::spawn(async move {
            let ctx = JobCtx { cancel: cancel.clone(), out: buf.clone() };
            // The whole job has a 30 minute budget.
            let timer = {
                let c = cancel.clone();
                tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_secs(30 * 60)).await;
                    c.cancel();
                })
            };
            let mut status = "success";
            // Serialize long-running system mutations, including package manager access.
            let guard = app.mutation.lock().await;
            for step in steps {
                if cancel.is_cancelled() {
                    status = "cancelled";
                    break;
                }
                buf.write_str(&format!("\u{2192} {}\n", step.name));
                if let Some(f) = step.run {
                    if let Err(e) = f(ctx.clone()).await {
                        buf.write_str(&format!("\nError: {e}\n"));
                        status = "failed";
                        break;
                    }
                    continue;
                }
                if let Err(e) = run_step(&cancel, &buf, &step.name, &step.args, &step.input).await {
                    buf.write_str(&format!("\nError: {e}\n"));
                    status = "failed";
                    break;
                }
            }
            drop(guard);
            timer.abort();
            let now = Time::now();
            {
                let mut inner = app.inner.lock().unwrap();
                if let Some(j) = inner.jobs.get_mut(&job_id) {
                    j.status = status.to_string();
                    j.finished = Some(now);
                }
                if status == "success" && (label == "system.linux-password" || label.starts_with("user.") && label != "user.create") {
                    inner.sessions = HashMap::<String, Session>::new();
                    app.save_sessions(&inner);
                }
                if let Some(j) = inner.jobs.get(&job_id) {
                    j.done.send_replace(true);
                }
            }
            app.audit("job", &label, status == "success");
        });
        Ok(id)
    }

    pub fn stop_jobs(&self) {
        let inner = self.inner.lock().unwrap();
        for j in inner.jobs.values() {
            j.cancel.cancel();
        }
    }
}

/// Executes a command step in its own process group, SIGTERM on cancel and
/// SIGKILL after 5 seconds (Go: `cmd.Cancel` + `WaitDelay`).
async fn run_step(cancel: &Cancel, buf: &Out, name: &str, args: &[String], input: &str) -> Result<(), String> {
    let (rd, wr) = make_pipe().map_err(|e| e.to_string())?;
    let wr2 = wr.try_clone().map_err(|e| e.to_string())?;
    let mut cmd = tokio::process::Command::new(name);
    cmd.args(args);
    base_env(&mut cmd, &[("LC_ALL", "C"), ("DEBIAN_FRONTEND", "noninteractive"), ("PATH", PATH_ENV)]);
    cmd.stdout(Stdio::from(wr)).stderr(Stdio::from(wr2));
    cmd.stdin(if input.is_empty() { Stdio::null() } else { Stdio::piped() });
    cmd.process_group(0);
    cmd.kill_on_drop(true);
    let spawned = cmd.spawn();
    drop(cmd);
    let mut child = spawned.map_err(|e| spawn_error(name, &e))?;
    let pid = child.id().map(|p| p as i32);
    let mut reader = tokio::net::unix::pipe::Receiver::from_owned_fd(rd).map_err(|e| e.to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        let data = input.as_bytes().to_vec();
        tokio::spawn(async move {
            use tokio::io::AsyncWriteExt;
            let _ = stdin.write_all(&data).await;
        });
    }
    let sink = buf.clone();
    let reading = async move {
        let mut b = [0u8; 8192];
        loop {
            match reader.read(&mut b).await {
                Ok(0) | Err(_) => break,
                Ok(n) => sink.write(&b[..n]),
            }
        }
    };
    tokio::pin!(reading);
    let mut cancelled = false;
    let mut reading_done = false;
    let status = loop {
        tokio::select! {
            r = child.wait() => break r,
            _ = &mut reading, if !reading_done => { reading_done = true; }
            _ = cancel.cancelled(), if !cancelled => {
                cancelled = true;
                if let Some(p) = pid {
                    // SAFETY: signalling the child's own process group.
                    unsafe { libc::kill(-p, libc::SIGTERM); }
                }
                let _ = tokio::time::timeout(Duration::from_secs(5), child.wait()).await;
                if let Some(p) = pid {
                    // SAFETY: as above.
                    unsafe { libc::kill(-p, libc::SIGKILL); }
                }
            }
        }
    };
    if !reading_done {
        let _ = tokio::time::timeout(Duration::from_secs(2), &mut reading).await;
    }
    if cancelled {
        return Err("signal: terminated".into());
    }
    match status {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(exit_text(s)),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capped_output() {
        let b = Out::new(10);
        b.write(b"123456789");
        b.write(b"ABCDE");
        assert_eq!(b.text(), "56789ABCDE");
    }

    #[tokio::test(flavor = "current_thread")]
    async fn command_captures_combined_output() {
        let (out, res) = command(&Cancel::new(), None, "", "sh", &["-c", "echo out; echo err 1>&2; exit 3"]).await;
        assert_eq!(out, "out\nerr\n");
        assert_eq!(res.unwrap_err(), "exit status 3");
        let (_, res) = run("definitely-not-a-command", &[]).await;
        assert!(res.unwrap_err().contains("executable file not found"));
        let (out, res) = command(&Cancel::new(), None, "hello", "cat", &[]).await;
        assert_eq!((out.as_str(), res.is_ok()), ("hello", true));
    }

    #[tokio::test(flavor = "current_thread")]
    async fn command_deadline_kills() {
        let (_, res) = command(&Cancel::new(), Some(Duration::from_millis(100)), "", "sleep", &["5"]).await;
        assert_eq!(res.unwrap_err(), "context deadline exceeded");
    }
}
