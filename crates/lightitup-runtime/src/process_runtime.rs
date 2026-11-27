//! Tier 2 Polyglot `process` widget runtime speaking NDJSON over stdio with deterministic
//! RAII child-process cleanup (`kill()` + `wait()` on drop) so processes never orphan.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use lightitup_protocol::{ProcessHostMsg, ProcessWidgetMsg, Rect, WidgetNode};
use serde_json::Value;

use crate::RuntimeError;

struct ChildProcessGuard(Option<Child>);

impl Drop for ChildProcessGuard {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// Resolves command + initial args for an external polyglot widget entrypoint.
pub fn resolve_process_command(entry_path: &Path) -> Command {
    let ext = entry_path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    match ext.as_str() {
        "py" => {
            let mut c = Command::new("python");
            c.arg(entry_path);
            c
        }
        "ps1" => {
            let mut c = Command::new("powershell");
            c.arg("-NoProfile")
                .arg("-ExecutionPolicy")
                .arg("Bypass")
                .arg("-File")
                .arg(entry_path);
            c
        }
        "js" | "mjs" | "ts" => {
            let mut c = Command::new("bun");
            c.arg(entry_path);
            c
        }
        "cmd" | "bat" => {
            let mut c = Command::new("cmd");
            c.arg("/C").arg(entry_path);
            c
        }
        _ => Command::new(entry_path),
    }
}

/// Runs a polyglot child process one-shot render exchange using LightItUp's NDJSON stdio protocol:
/// sends `init` + `source` messages to stdin, closes stdin, and reads lines until `render`.
pub fn render_process_widget(
    widget_id: &str,
    entry_path: &Path,
    working_dir: Option<&Path>,
    sources: &BTreeMap<String, Value>,
    config: &Value,
    bounds: Rect,
    timeout_ms: u64,
) -> Result<WidgetNode, RuntimeError> {
    let mut cmd = resolve_process_command(entry_path);
    if let Some(dir) = working_dir {
        cmd.current_dir(dir);
    }
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let child = cmd
        .spawn()
        .map_err(|e| RuntimeError::Process(format!("failed to spawn `{}`: {e}", entry_path.display())))?;
    let mut guard = ChildProcessGuard(Some(child));

    let stdin = guard
        .0
        .as_mut()
        .and_then(|c| c.stdin.take())
        .ok_or_else(|| RuntimeError::Process("missing child stdin".into()))?;
    let stdout = guard
        .0
        .as_mut()
        .and_then(|c| c.stdout.take())
        .ok_or_else(|| RuntimeError::Process("missing child stdout".into()))?;

    {
        let mut writer = stdin;
        let init_line = serde_json::to_string(&ProcessHostMsg::Init {
            widget_id: widget_id.to_string(),
            config: config.clone(),
            bounds,
        })?;
        writeln!(writer, "{init_line}").map_err(|e| RuntimeError::Process(e.to_string()))?;

        for (topic, data) in sources {
            let src_line = serde_json::to_string(&ProcessHostMsg::Source {
                topic: topic.clone(),
                data: data.clone(),
            })?;
            writeln!(writer, "{src_line}").map_err(|e| RuntimeError::Process(e.to_string()))?;
        }
        writer.flush().map_err(|e| RuntimeError::Process(e.to_string()))?;
        // Dropping `writer` signals EOF cleanly so one-shot scripts finish and return `render`.
    }

    let (line_tx, line_rx) = mpsc::channel::<Result<Option<String>, String>>();
    let reader_handle = std::thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        loop {
            let mut line = String::new();
            match reader.read_line(&mut line) {
                Ok(0) => {
                    let _ = line_tx.send(Ok(None));
                    break;
                }
                Ok(_) => {
                    if line_tx.send(Ok(Some(line))).is_err() {
                        break;
                    }
                }
                Err(err) => {
                    let _ = line_tx.send(Err(err.to_string()));
                    break;
                }
            }
        }
    });

    let deadline = Instant::now() + Duration::from_millis(timeout_ms.max(250));
    let mut rendered_tree: Option<WidgetNode> = None;

    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(RuntimeError::Process(format!(
                "process widget `{widget_id}` timed out after {timeout_ms} ms"
            )));
        }
        match line_rx.recv_timeout(remaining) {
            Ok(Ok(Some(raw))) => {
                let trimmed = raw.trim();
                if trimmed.is_empty() {
                    continue;
                }
                if let Ok(ProcessWidgetMsg::Render { tree }) =
                    serde_json::from_str::<ProcessWidgetMsg>(trimmed)
                {
                    rendered_tree = Some(tree);
                    break;
                }
            }
            Ok(Ok(None)) => break,
            Ok(Err(e)) => return Err(RuntimeError::Process(format!("stdout read error: {e}"))),
            Err(_) => {
                return Err(RuntimeError::Process(format!(
                    "process widget `{widget_id}` timed out waiting for render"
                )));
            }
        }
    }

    drop(line_rx);
    if let Some(mut c) = guard.0.take() {
        // Kill if still running after emitting its render tree, then reap cleanly.
        let _ = c.kill();
        let _ = c.wait();
    }
    let _ = reader_handle.join();

    rendered_tree.ok_or_else(|| {
        RuntimeError::Process(format!(
            "process widget `{widget_id}` exited without emitting `{{\"type\":\"render\",...}}`"
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use lightitup_protocol::NodeKind;
    use serde_json::json;
    use std::fs;

    #[test]
    fn executes_powershell_ndjson_widget_and_reaps_child() {
        let dir = std::env::temp_dir().join("lightitup-proc-runtime-test");
        let _ = fs::create_dir_all(&dir);
        let script_path = dir.join("widget.ps1");

        let ps_code = r##"
$lines = [Console]::In.ReadToEnd()
$msg = @{
  type = "render"
  tree = @{
    kind = "Box"
    style = @{ width = 200; height = 80; background = "#141413" }
    children = @(
      @{ kind = "Text"; text = "Polyglot NDJSON OK" }
    )
  }
} | ConvertTo-Json -Depth 6 -Compress
Write-Output $msg
"##;
        fs::write(&script_path, ps_code).unwrap();

        let mut sources = BTreeMap::new();
        sources.insert("system.cpu".into(), json!({ "usage": 12 }));

        let tree = render_process_widget(
            "proc-test",
            &script_path,
            Some(&dir),
            &sources,
            &json!({}),
            Rect {
                x: 0,
                y: 0,
                width: 200,
                height: 80,
            },
            5000,
        )
        .expect("process widget should emit valid WidgetNode tree");

        assert_eq!(tree.kind, NodeKind::Box);
        assert_eq!(tree.children[0].text.as_deref(), Some("Polyglot NDJSON OK"));

        let _ = fs::remove_dir_all(&dir);
    }
}
