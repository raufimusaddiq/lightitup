//! Structured `argv` command datasource runner (never invokes raw shell strings)
//! with timeout enforcement and deterministic RAII child process cleanup.

use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use chrono::Local;
use lightitup_protocol::{SourceStatus, TopicEnvelope};
use serde_json::{Value, json};

struct CmdChildGuard(Option<Child>);

impl Drop for CmdChildGuard {
    fn drop(&mut self) {
        if let Some(mut c) = self.0.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

/// Runs a structured `argv` command directly with strict timeout & child-reap safety.
pub fn run_command_source(
    topic: &str,
    argv: &[String],
    parser: &str,
    working_dir: Option<&Path>,
    timeout_ms: u64,
) -> TopicEnvelope {
    let start = Instant::now();
    let now_ms = Local::now().timestamp_millis();

    if argv.is_empty() {
        return TopicEnvelope {
            topic: topic.into(),
            status: SourceStatus::Error,
            updated_at_ms: now_ms,
            latency_ms: 0,
            data: Value::Null,
            error: Some("command `argv` cannot be empty".into()),
        };
    }

    match run_argv_raw(argv, working_dir, timeout_ms) {
        Ok((code, stdout_str, stderr_str)) => {
            let parser_kind = parser.trim().to_ascii_lowercase();
            let data = match parser_kind.as_str() {
                "json" => match serde_json::from_str::<Value>(stdout_str.trim()) {
                    Ok(v) => v,
                    Err(err) => {
                        return TopicEnvelope {
                            topic: topic.into(),
                            status: SourceStatus::Error,
                            updated_at_ms: now_ms,
                            latency_ms: start.elapsed().as_millis() as u64,
                            data: json!({ "exitCode": code, "stdout": stdout_str }),
                            error: Some(format!("command stdout is not valid JSON: {err}")),
                        };
                    }
                },
                "lines" => {
                    let lines: Vec<&str> = stdout_str.lines().collect();
                    json!({ "exitCode": code, "lines": lines, "count": lines.len() })
                }
                _ => json!({ "exitCode": code, "text": stdout_str.trim_end(), "stderr": stderr_str.trim_end() }),
            };
            TopicEnvelope {
                topic: topic.into(),
                status: if code == 0 {
                    SourceStatus::Ok
                } else {
                    SourceStatus::Error
                },
                updated_at_ms: now_ms,
                latency_ms: start.elapsed().as_millis() as u64,
                data,
                error: if code == 0 {
                    None
                } else {
                    Some(format!("command exited with code {code}: {}", stderr_str.trim()))
                },
            }
        }
        Err(err) => TopicEnvelope {
            topic: topic.into(),
            status: SourceStatus::Error,
            updated_at_ms: now_ms,
            latency_ms: start.elapsed().as_millis() as u64,
            data: Value::Null,
            error: Some(err),
        },
    }
}

pub(crate) fn run_argv_raw(
    argv: &[String],
    working_dir: Option<&Path>,
    timeout_ms: u64,
) -> Result<(i32, String, String), String> {
    if argv.iter().any(|a| a.contains('\0')) {
        return Err("command arguments cannot contain null bytes".into());
    }
    let mut cmd = Command::new(&argv[0]);
    if argv.len() > 1 {
        cmd.args(&argv[1..]);
    }
    if let Some(dir) = working_dir {
        cmd.current_dir(dir);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let child = cmd
        .spawn()
        .map_err(|e| format!("failed to spawn `{}`: {e}", argv[0]))?;
    let mut guard = CmdChildGuard(Some(child));
    let mut stdout = guard.0.as_mut().and_then(|c| c.stdout.take());
    let mut stderr = guard.0.as_mut().and_then(|c| c.stderr.take());

    let out_handle = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(ref mut r) = stdout {
            let _ = r.read_to_string(&mut s);
        }
        s
    });
    let err_handle = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(ref mut r) = stderr {
            let _ = r.read_to_string(&mut s);
        }
        s
    });

    let deadline = Instant::now() + Duration::from_millis(timeout_ms.max(250));
    let (done_tx, done_rx) = mpsc::channel();
    let mut child_ref = guard.0.take().unwrap();
    let wait_thread = std::thread::spawn(move || {
        let status = child_ref.wait();
        let _ = done_tx.send(status.map(|s| s.code().unwrap_or(-1)));
    });

    match done_rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
        Ok(Ok(code)) => {
            let _ = wait_thread.join();
            let out = out_handle.join().unwrap_or_default();
            let err = err_handle.join().unwrap_or_default();
            Ok((code, out, err))
        }
        Ok(Err(e)) => Err(format!("wait error: {e}")),
        Err(_) => Err(format!("command `{}` timed out after {timeout_ms} ms", argv[0])),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_structured_command_and_parses_json() {
        let argv = vec![
            "powershell".into(),
            "-NoProfile".into(),
            "-Command".into(),
            "@{ ok = $true; count = 42 } | ConvertTo-Json -Compress".into(),
        ];
        let env = run_command_source("cmd-test", &argv, "json", None, 5000);
        assert_eq!(env.status, SourceStatus::Ok, "error: {:?}", env.error);
        assert_eq!(env.data["ok"], true);
        assert_eq!(env.data["count"], 42);
    }
}
