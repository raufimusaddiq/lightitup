//! Bidirectional custom action execution (`builtin`, `fs`, `http`, `command`, `emit`)
//! with DPAPI `${secret:...}` interpolation and injection-safe `{{param}}` substitution.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

use lightitup_protocol::{ActionKind, ActionSpec, SourceStatus};
use serde_json::{Value, json};

use crate::command_source::run_argv_raw;
use crate::fs_source::resolve_source_path;
use crate::http_source::fetch_http_source_with_vault;
use crate::vault::SecretVault;
use crate::win_sensors::{
    adjust_display_brightness, adjust_master_volume_delta, control_media, empty_recycle_bin,
    launch_target, lock_workstation, set_clipboard_text, set_display_brightness,
    set_master_volume_scalar, set_or_toggle_radio, toggle_master_mute,
};

/// Executes a declared widget `[[actions]]` entry safely.
pub fn execute_action(
    spec: &ActionSpec,
    args: &Value,
    base_dir: Option<&Path>,
    vault: Option<&SecretVault>,
) -> Result<Value, String> {
    match &spec.kind {
        ActionKind::Builtin { op } => execute_builtin_op(op, args),
        ActionKind::Fs { op, path } => execute_fs_op(op, path, args, base_dir),
        ActionKind::Http {
            url,
            method,
            headers,
            ..
        } => {
            let final_url = interpolate_params(url, args)?;
            let mut final_headers = BTreeMap::new();
            for (k, v) in headers {
                final_headers.insert(k.clone(), interpolate_params(v, args)?);
            }
            let env = fetch_http_source_with_vault(
                &spec.id,
                &final_url,
                method,
                &final_headers,
                Some("auto"),
                vault,
            );
            if env.status == SourceStatus::Ok {
                Ok(env.data)
            } else {
                Err(env.error.unwrap_or_else(|| "HTTP action failed".into()))
            }
        }
        ActionKind::Command { argv } => {
            if argv.is_empty() {
                return Err("command action `argv` cannot be empty".into());
            }
            let mut resolved = Vec::with_capacity(argv.len());
            for a in argv {
                let s = interpolate_params(a, args)?;
                if s.contains('\n') || s.contains('\r') || s.contains('\0') {
                    return Err("command argument contains illegal control character".into());
                }
                resolved.push(s);
            }
            let (code, stdout, stderr) = run_argv_raw(&resolved, base_dir, 5000)?;
            if code == 0 {
                Ok(json!({ "exitCode": code, "stdout": stdout.trim_end() }))
            } else {
                Err(format!(
                    "command exited with code {code}: {}",
                    stderr.trim()
                ))
            }
        }
        ActionKind::Emit { event } => Ok(json!({ "emitted": event, "args": args })),
        ActionKind::Process => Ok(json!({ "forwarded": spec.id, "args": args })),
    }
}

fn execute_builtin_op(op: &str, args: &Value) -> Result<Value, String> {
    match op {
        "audio.set_volume" => {
            let v = args
                .get("volume")
                .or_else(|| args.get("value"))
                .and_then(|v| v.as_f64())
                .ok_or("audio.set_volume requires `volume` (0..100)")?;
            let scalar = if v > 1.0 || args.get("volume").is_some() {
                (v as f32) / 100.0
            } else {
                v as f32
            };
            set_master_volume_scalar(scalar)
        }
        "audio.adjust_volume" => {
            let delta = args
                .get("delta")
                .and_then(|v| v.as_f64())
                .unwrap_or(5.0) as f32;
            adjust_master_volume_delta(delta)
        }
        "audio.toggle_mute" => toggle_master_mute(),
        "display.set_brightness" => {
            let pct = args
                .get("percent")
                .or_else(|| args.get("value"))
                .and_then(|v| v.as_u64())
                .ok_or("display.set_brightness requires integer `percent` (0..100)")?
                as u32;
            set_display_brightness(pct)
        }
        "display.adjust_brightness" => {
            let delta = args
                .get("delta")
                .and_then(|v| v.as_i64())
                .unwrap_or(10) as i32;
            adjust_display_brightness(delta)
        }
        "os.wifi_toggle" => set_or_toggle_radio("wifi", None),
        "os.wifi_set" => {
            let enabled = args
                .get("enabled")
                .or_else(|| args.get("on"))
                .and_then(|v| v.as_bool())
                .ok_or("os.wifi_set requires boolean `enabled`")?;
            set_or_toggle_radio("wifi", Some(enabled))
        }
        "os.bluetooth_toggle" => set_or_toggle_radio("bluetooth", None),
        "os.bluetooth_set" => {
            let enabled = args
                .get("enabled")
                .or_else(|| args.get("on"))
                .and_then(|v| v.as_bool())
                .ok_or("os.bluetooth_set requires boolean `enabled`")?;
            set_or_toggle_radio("bluetooth", Some(enabled))
        }
        "media.play_pause" | "media.next" | "media.prev" => control_media(op),
        "os.clipboard_set" => {
            let text = args
                .get("text")
                .and_then(|v| v.as_str())
                .ok_or("os.clipboard_set requires string `text`")?;
            set_clipboard_text(text)
        }
        "os.launch" => {
            let target = args
                .get("target")
                .or_else(|| args.get("url"))
                .and_then(|v| v.as_str())
                .ok_or("os.launch requires string `target` or `url`")?;
            launch_target(target)
        }
        "os.empty_recycle_bin" => empty_recycle_bin(),
        "os.lock" => lock_workstation(),
        other => Err(format!("unsupported builtin action `{other}`")),
    }
}

fn execute_fs_op(
    op: &str,
    raw_path: &str,
    args: &Value,
    base_dir: Option<&Path>,
) -> Result<Value, String> {
    let path = resolve_source_path(raw_path, base_dir);
    match op {
        "toggle_markdown_task" => {
            let line_num = args
                .get("line")
                .and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
                .ok_or("toggle_markdown_task requires 1-based integer `line`")?
                as usize;
            if line_num == 0 {
                return Err("line number must be >= 1".into());
            }
            let content = fs::read_to_string(&path)
                .map_err(|e| format!("failed to read `{}`: {e}", path.display()))?;
            let newline = if content.contains("\r\n") { "\r\n" } else { "\n" };
            let trailing_nl = content.ends_with('\n');
            let mut lines: Vec<String> = content.lines().map(ToString::to_string).collect();
            let idx = line_num - 1;
            let target = lines
                .get_mut(idx)
                .ok_or_else(|| format!("line {line_num} out of bounds in `{}`", path.display()))?;

            let indent_len = target.len() - target.trim_start().len();
            let (indent, rest) = target.split_at(indent_len);
            let (toggled, now_checked) = if let Some(after) = rest.strip_prefix("- [ ] ") {
                (format!("{indent}- [x] {after}"), true)
            } else if let Some(after) = rest
                .strip_prefix("- [x] ")
                .or_else(|| rest.strip_prefix("- [X] "))
            {
                (format!("{indent}- [ ] {after}"), false)
            } else if let Some(after) = rest.strip_prefix("* [ ] ") {
                (format!("{indent}* [x] {after}"), true)
            } else if let Some(after) = rest
                .strip_prefix("* [x] ")
                .or_else(|| rest.strip_prefix("* [X] "))
            {
                (format!("{indent}* [ ] {after}"), false)
            } else {
                return Err(format!("line {line_num} is not a markdown task"));
            };

            *target = toggled;
            let mut rebuilt = lines.join(newline);
            if trailing_nl && !rebuilt.is_empty() {
                rebuilt.push_str(newline);
            }
            fs::write(&path, rebuilt)
                .map_err(|e| format!("failed to write `{}`: {e}", path.display()))?;

            Ok(json!({
                "path": path.to_string_lossy(),
                "line": line_num,
                "checked": now_checked,
            }))
        }
        "append_line" => {
            let text = args
                .get("text")
                .and_then(|v| v.as_str())
                .ok_or("append_line requires string `text`")?;
            let clean = text.replace(['\r', '\n', '\0'], " ");
            let mut f = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
                .map_err(|e| format!("failed to open `{}`: {e}", path.display()))?;
            writeln!(f, "{clean}").map_err(|e| e.to_string())?;
            Ok(json!({ "path": path.to_string_lossy(), "appended": clean }))
        }
        other => Err(format!("unsupported fs action `{other}`")),
    }
}

fn interpolate_params(input: &str, args: &Value) -> Result<String, String> {
    if !input.contains("{{") {
        return Ok(input.to_string());
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else {
            out.push_str(&rest[start..]);
            return Ok(out);
        };
        let key = after[..end].trim();
        let val = args
            .get(key)
            .ok_or_else(|| format!("missing action parameter `{{{{{key}}}}}`"))?;
        match val {
            Value::String(s) => out.push_str(s),
            Value::Number(n) => out.push_str(&n.to_string()),
            Value::Bool(b) => out.push_str(&b.to_string()),
            _ => out.push_str(&val.to_string()),
        }
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs_source::read_fs_source;

    #[test]
    fn interpolate_params_is_single_pass_identity_and_clean_on_missing() {
        let args = json!({ "who": "{{other}}", "count": 7 });
        assert_eq!(
            interpolate_params("hi {{who}}", &args).unwrap(),
            "hi {{other}}"
        );
        assert_eq!(
            interpolate_params("no placeholders ${secret:X}", &args).unwrap(),
            "no placeholders ${secret:X}"
        );
        assert_eq!(interpolate_params("{{count}}", &args).unwrap(), "7");
        assert!(interpolate_params("{{missing}}", &args).is_err());
    }

    #[test]
    fn toggles_markdown_task_on_disk() {
        let dir = std::env::temp_dir().join("lightitup-action-fs-test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("notes.md");
        fs::write(&file, "# Tasks\n- [ ] Build action\n- [x] Done\n").unwrap();

        let spec = ActionSpec {
            id: "toggle_todo".into(),
            kind: ActionKind::Fs {
                op: "toggle_markdown_task".into(),
                path: "notes.md".into(),
            },
            params: BTreeMap::new(),
        };

        let r1 = execute_action(&spec, &json!({ "line": 2 }), Some(&dir), None)
            .expect("toggle 1 should pass");
        assert_eq!(r1["checked"], true);

        let parsed = read_fs_source("todos", "notes.md", "markdown-tasks", Some(&dir));
        assert_eq!(parsed.data["completed"], 2);

        let r2 = execute_action(&spec, &json!({ "line": 2 }), Some(&dir), None)
            .expect("toggle 2 should pass");
        assert_eq!(r2["checked"], false);

        let _ = fs::remove_dir_all(&dir);
    }
}
