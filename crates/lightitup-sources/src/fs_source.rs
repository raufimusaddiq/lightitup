use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use chrono::Local;
use lightitup_protocol::{SourceStatus, TopicEnvelope};
use serde_json::{Map, Value, json};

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
        "toml" => match toml::from_str::<toml::Value>(&text) {
            Ok(tv) => match serde_json::to_value(&tv) {
                Ok(jv) => (SourceStatus::Ok, jv, None),
                Err(err) => (SourceStatus::Error, Value::Null, Some(err.to_string())),
            },
            Err(err) => (
                SourceStatus::Error,
                Value::Null,
                Some(format!("invalid TOML in `{}`: {err}", path.display())),
            ),
        },
        "yaml" | "yml" => (SourceStatus::Ok, parse_simple_yaml(&text), None),
        "jsonl-tail" | "jsonl_tail" | "jsonl" => {
            let mut entries = Vec::new();
            let all_lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
            let tail = &all_lines[all_lines.len().saturating_sub(50)..];
            for l in tail {
                if let Ok(v) = serde_json::from_str::<Value>(l) {
                    entries.push(v);
                } else {
                    entries.push(Value::String((*l).to_string()));
                }
            }
            let count = entries.len();
            (
                SourceStatus::Ok,
                json!({ "items": entries, "count": count }),
                None,
            )
        }
        "csv" => {
            let rows = parse_simple_csv(&text);
            let count = rows.len();
            (
                SourceStatus::Ok,
                json!({ "rows": rows, "count": count }),
                None,
            )
        }
        "sqlite-query" | "sqlite_query" | "sqlite" => {
            let sql = "SELECT name FROM sqlite_master WHERE type='table' LIMIT 50;";
            match Command::new("sqlite3")
                .arg("-json")
                .arg("-readonly")
                .arg(&path)
                .arg(sql)
                .output()
            {
                Ok(out) if out.status.success() => {
                    let raw = String::from_utf8_lossy(&out.stdout);
                    let rows: Value = serde_json::from_str(raw.trim()).unwrap_or(json!([]));
                    (SourceStatus::Ok, json!({ "rows": rows }), None)
                }
                Ok(out) => (
                    SourceStatus::Error,
                    Value::Null,
                    Some(String::from_utf8_lossy(&out.stderr).trim().to_string()),
                ),
                Err(err) => (
                    SourceStatus::Unavailable,
                    Value::Null,
                    Some(format!("sqlite3 CLI not found for `{}`: {err}", path.display())),
                ),
            }
        }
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

fn parse_simple_yaml(text: &str) -> Value {
    let mut root = Map::new();
    let mut cur_list_key: Option<String> = None;
    for raw in text.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed == "---" {
            continue;
        }
        if let Some(item) = trimmed.strip_prefix("- ")
            && let Some(key) = &cur_list_key
            && let Some(Value::Array(arr)) = root.get_mut(key)
        {
            arr.push(parse_scalar_yaml(item));
            continue;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            let key = k.trim().to_string();
            let val = v.trim();
            if val.is_empty() {
                root.insert(key.clone(), Value::Array(Vec::new()));
                cur_list_key = Some(key);
            } else {
                cur_list_key = None;
                root.insert(key, parse_scalar_yaml(val));
            }
        }
    }
    Value::Object(root)
}

fn parse_scalar_yaml(raw: &str) -> Value {
    let s = raw.trim().trim_matches('"').trim_matches('\'');
    if s == "true" {
        Value::Bool(true)
    } else if s == "false" {
        Value::Bool(false)
    } else if let Ok(n) = s.parse::<i64>() {
        Value::from(n)
    } else if let Ok(f) = s.parse::<f64>() {
        Value::from(f)
    } else {
        Value::String(s.to_string())
    }
}

fn parse_simple_csv(text: &str) -> Vec<Value> {
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let Some(header_line) = lines.next() else {
        return Vec::new();
    };
    let headers: Vec<String> = header_line
        .split(',')
        .map(|h| h.trim().trim_matches('"').to_string())
        .collect();
    let mut out = Vec::new();
    for line in lines {
        let vals: Vec<&str> = line.split(',').collect();
        let mut obj = Map::new();
        for (i, h) in headers.iter().enumerate() {
            let v = vals.get(i).copied().unwrap_or("").trim().trim_matches('"');
            obj.insert(h.clone(), parse_scalar_yaml(v));
        }
        out.push(Value::Object(obj));
    }
    out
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

    #[test]
    fn parses_toml_yaml_jsonl_and_csv_sources() {
        let dir = std::env::temp_dir().join("lightitup-fs-extra-parsers");
        let _ = fs::create_dir_all(&dir);

        let toml_p = dir.join("cfg.toml");
        fs::write(&toml_p, "port = 7777\nname = \"lightitup\"\n").unwrap();
        let t_env = read_fs_source("cfg", "cfg.toml", "toml", Some(&dir));
        assert_eq!(t_env.status, SourceStatus::Ok);
        assert_eq!(t_env.data["port"], 7777);

        let yaml_p = dir.join("info.yaml");
        fs::write(&yaml_p, "env: prod\ntags:\n  - native\n  - rust\n").unwrap();
        let y_env = read_fs_source("info", "info.yaml", "yaml", Some(&dir));
        assert_eq!(y_env.data["env"], "prod");
        assert_eq!(y_env.data["tags"][1], "rust");

        let jsonl_p = dir.join("events.jsonl");
        fs::write(&jsonl_p, "{\"id\":1}\n{\"id\":2}\n").unwrap();
        let j_env = read_fs_source("ev", "events.jsonl", "jsonl-tail", Some(&dir));
        assert_eq!(j_env.data["count"], 2);
        assert_eq!(j_env.data["items"][1]["id"], 2);

        let csv_p = dir.join("metrics.csv");
        fs::write(&csv_p, "host,cpu\nalpha,14.5\n").unwrap();
        let c_env = read_fs_source("m", "metrics.csv", "csv", Some(&dir));
        assert_eq!(c_env.data["rows"][0]["host"], "alpha");

        let _ = fs::remove_dir_all(&dir);
    }
}
