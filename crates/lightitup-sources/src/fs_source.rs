use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use chrono::Local;
use lightitup_protocol::{SourceStatus, TopicEnvelope};
use serde_json::{Value, json};

/// Resolves a datasource path relative to `base_dir` when it is not already absolute.
pub fn resolve_source_path(raw_path: &str, base_dir: Option<&Path>) -> PathBuf {
    let p = Path::new(raw_path);
    if p.is_absolute() {
        p.to_path_buf()
    } else if let Some(base) = base_dir {
        base.join(p)
    } else {
        p.to_path_buf()
    }
}

/// Reads and parses a local filesystem datasource into a canonical `TopicEnvelope`.
///
/// Supported `parser` values:
/// - `"raw"` / `"text"`: `{ "text": "...", "bytes": N }`
/// - `"json"`: parsed JSON `Value`
/// - `"lines"`: `{ "lines": [...], "count": N }`
/// - `"markdown-tasks"`: `{ "items": [{ "line": 1, "checked": false, "text": "..." }], "total": N, "completed": M, "remaining": K }`
pub fn read_fs_source(
    topic: &str,
    raw_path: &str,
    parser: &str,
    base_dir: Option<&Path>,
) -> TopicEnvelope {
    let start = Instant::now();
    let now_ms = Local::now().timestamp_millis();
    let path = resolve_source_path(raw_path, base_dir);

    let text = match fs::read_to_string(&path) {
        Ok(s) => s,
        Err(err) => {
            return TopicEnvelope {
                topic: topic.to_string(),
                status: SourceStatus::Error,
                updated_at_ms: now_ms,
                latency_ms: start.elapsed().as_millis() as u64,
                data: Value::Null,
                error: Some(format!("failed to read `{}`: {err}", path.display())),
            };
        }
    };

    let (status, data, error) = match parser.trim().to_ascii_lowercase().as_str() {
        "json" => match serde_json::from_str::<Value>(&text) {
            Ok(v) => (SourceStatus::Ok, v, None),
            Err(err) => (
                SourceStatus::Error,
                Value::Null,
                Some(format!("invalid JSON in `{}`: {err}", path.display())),
            ),
        },
        "lines" => {
            let lines: Vec<&str> = text.lines().collect();
            let count = lines.len();
            (
                SourceStatus::Ok,
                json!({ "lines": lines, "count": count }),
                None,
            )
        }
        "markdown-tasks" | "markdown_tasks" => {
            let mut items = Vec::new();
            let mut completed = 0usize;
            for (idx, line) in text.lines().enumerate() {
                let trimmed = line.trim_start();
                let (checked, rest) = if let Some(r) = trimmed
                    .strip_prefix("- [x] ")
                    .or_else(|| trimmed.strip_prefix("- [X] "))
                    .or_else(|| trimmed.strip_prefix("* [x] "))
                    .or_else(|| trimmed.strip_prefix("* [X] "))
                {
                    (true, r)
                } else if let Some(r) = trimmed
                    .strip_prefix("- [ ] ")
                    .or_else(|| trimmed.strip_prefix("* [ ] "))
                {
                    (false, r)
                } else {
                    continue;
                };
                if checked {
                    completed += 1;
                }
                items.push(json!({
                    "line": idx + 1,
                    "checked": checked,
                    "text": rest.trim(),
                }));
            }
            let total = items.len();
            (
                SourceStatus::Ok,
                json!({
                    "items": items,
                    "total": total,
                    "completed": completed,
                    "remaining": total.saturating_sub(completed),
                }),
                None,
            )
        }
        _ => (
            SourceStatus::Ok,
            json!({
                "text": text,
                "bytes": text.len(),
                "path": path.to_string_lossy(),
            }),
            None,
        ),
    };

    TopicEnvelope {
        topic: topic.to_string(),
        status,
        updated_at_ms: now_ms,
        latency_ms: start.elapsed().as_millis() as u64,
        data,
        error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_markdown_tasks_from_file() {
        let dir = std::env::temp_dir().join("lightitup-fs-source-test");
        let _ = fs::create_dir_all(&dir);
        let file = dir.join("tasks.md");
        fs::write(
            &file,
            "# Today\n- [x] Ship Milestone 1A\n- [ ] Build live daemon\n* [X] Add README\n",
        )
        .unwrap();

        let env = read_fs_source("todos", "tasks.md", "markdown-tasks", Some(&dir));
        assert_eq!(env.status, SourceStatus::Ok);
        assert_eq!(env.data["total"], 3);
        assert_eq!(env.data["completed"], 2);
        assert_eq!(env.data["remaining"], 1);
        assert_eq!(env.data["items"][1]["text"], "Build live daemon");
        assert_eq!(env.data["items"][1]["checked"], false);

        let _ = fs::remove_file(&file);
    }
}
