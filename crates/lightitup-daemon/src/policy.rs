//! Capability & permission policy enforcement (`balanced`, `strict`, `dev`) with persistent
//! per-widget approval grants and native Win32 confirmation prompts for elevated capabilities.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

use lightitup_protocol::{ActionKind, ActionSpec, SourceSpec, WidgetManifest};
use lightitup_sources::resolve_source_path;
use serde::{Deserialize, Serialize};
use windows::Win32::UI::WindowsAndMessaging::{
    IDYES, MB_ICONWARNING, MB_SETFOREGROUND, MB_TOPMOST, MB_YESNO, MessageBoxW,
};
use windows::core::PCWSTR;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum SecurityPolicyMode {
    #[default]
    Balanced,
    Strict,
    Dev,
}

#[derive(Debug, Clone)]
pub struct PolicyEngine {
    pub mode: SecurityPolicyMode,
    pub grants: BTreeMap<String, BTreeSet<String>>,
}

impl Default for PolicyEngine {
    fn default() -> Self {
        Self::new(SecurityPolicyMode::Balanced, BTreeMap::new())
    }
}

impl PolicyEngine {
    pub fn new(mode: SecurityPolicyMode, raw_grants: BTreeMap<String, Vec<String>>) -> Self {
        let grants = raw_grants
            .into_iter()
            .map(|(k, v)| (k, v.into_iter().collect()))
            .collect();
        Self { mode, grants }
    }

    pub fn export_grants(&self) -> BTreeMap<String, Vec<String>> {
        self.grants
            .iter()
            .map(|(k, set)| (k.clone(), set.iter().cloned().collect()))
            .collect()
    }

    pub fn total_grants(&self) -> usize {
        self.grants.values().map(|s| s.len()).sum()
    }

    pub fn approve(&mut self, widget_id: &str, capability: impl Into<String>) {
        self.grants
            .entry(widget_id.to_string())
            .or_default()
            .insert(capability.into());
    }

    fn is_granted(&self, widget_id: &str, cap: &str) -> bool {
        self.grants
            .get(widget_id)
            .is_some_and(|set| set.contains(cap))
    }

    fn require_approval(
        &mut self,
        widget_id: &str,
        capability: &str,
        summary: &str,
        interactive: bool,
    ) -> Result<(), String> {
        if self.is_granted(widget_id, capability) {
            return Ok(());
        }
        if !interactive {
            return Err(format!(
                "permission denied by `{:?}` policy for widget `{widget_id}`: missing approval for `{capability}` ({summary}). Approve via `lightitup policy approve {widget_id} {capability}` or switch policy mode.",
                self.mode
            ));
        }

        let title: Vec<u16> = "LightItUp Security Approval\0".encode_utf16().collect();
        let body_str = format!(
            "Widget `{widget_id}` is requesting an elevated capability:\n\n{summary}\n\nCapability: {capability}\nPolicy mode: {:?}\n\nAllow and remember this decision?",
            self.mode
        );
        let body: Vec<u16> = body_str.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: Standard Win32 synchronous approval prompt when interactive desktop session is active.
        let choice = unsafe {
            MessageBoxW(
                None,
                PCWSTR(body.as_ptr()),
                PCWSTR(title.as_ptr()),
                MB_YESNO | MB_ICONWARNING | MB_SETFOREGROUND | MB_TOPMOST,
            )
        };
        if choice == IDYES {
            self.approve(widget_id, capability);
            Ok(())
        } else {
            Err(format!(
                "user denied `{capability}` for widget `{widget_id}`"
            ))
        }
    }

    /// Enforces manifest + runtime policy checks for a declared datasource.
    pub fn check_source(
        &mut self,
        widget_id: &str,
        widget_dir: &Path,
        manifest: &WidgetManifest,
        spec: &SourceSpec,
        interactive: bool,
    ) -> Result<(), String> {
        if self.mode == SecurityPolicyMode::Dev {
            return Ok(());
        }

        match spec {
            SourceSpec::Builtin { .. } | SourceSpec::Push { .. } | SourceSpec::Script { .. } => {
                Ok(())
            }
            SourceSpec::Fs { path, .. } => {
                if is_inside_dir(path, widget_dir) && self.mode == SecurityPolicyMode::Balanced {
                    return Ok(());
                }
                let resolved = resolve_source_path(path, Some(widget_dir));
                let declared = manifest
                    .permissions
                    .fs_read
                    .iter()
                    .any(|p| p == path || resolve_source_path(p, Some(widget_dir)) == resolved);
                if !declared && (!is_inside_dir(path, widget_dir) || self.mode == SecurityPolicyMode::Strict)
                {
                    return Err(format!(
                        "widget `{widget_id}` must declare `{path}` under [permissions].fs_read"
                    ));
                }
                if !is_inside_dir(path, widget_dir) {
                    let cap = format!("fs_read:{}", resolved.to_string_lossy());
                    self.require_approval(
                        widget_id,
                        &cap,
                        &format!("Read external file `{}`", resolved.display()),
                        interactive,
                    )?;
                }
                Ok(())
            }
            SourceSpec::Http { url, .. } | SourceSpec::Stream { url, .. } => {
                if self.mode == SecurityPolicyMode::Balanced && is_localhost_url(url) {
                    return Ok(());
                }
                let host_port = extract_url_host_port(url);
                let declared = manifest
                    .permissions
                    .network
                    .iter()
                    .any(|n| n == url || n == &host_port || n == "*");
                if !declared {
                    return Err(format!(
                        "widget `{widget_id}` must declare `{host_port}` under [permissions].network"
                    ));
                }
                if !is_localhost_url(url) || self.mode == SecurityPolicyMode::Strict {
                    let cap = format!("network:{host_port}");
                    self.require_approval(
                        widget_id,
                        &cap,
                        &format!("Network access to `{url}`"),
                        interactive,
                    )?;
                }
                Ok(())
            }
            SourceSpec::Shm { name, .. } => {
                if self.mode == SecurityPolicyMode::Balanced {
                    return Ok(());
                }
                if !manifest.permissions.shm.iter().any(|s| s == name || s == "*") {
                    return Err(format!(
                        "widget `{widget_id}` must declare `{name}` under [permissions].shm in strict mode"
                    ));
                }
                self.require_approval(
                    widget_id,
                    &format!("shm:{name}"),
                    &format!("Read shared memory section `{name}`"),
                    interactive,
                )
            }
            SourceSpec::Command { cmd, .. } => {
                if !manifest.permissions.command {
                    return Err(format!(
                        "widget `{widget_id}` must set `[permissions].command = true` to run command sources"
                    ));
                }
                let prog = cmd.first().map(String::as_str).unwrap_or("command");
                self.require_approval(
                    widget_id,
                    &format!("command:{prog}"),
                    &format!("Execute command datasource `{}`", cmd.join(" ")),
                    interactive,
                )
            }
        }
    }

    /// Enforces manifest + runtime policy checks for a declared `[[actions]]` invocation.
    pub fn check_action(
        &mut self,
        widget_id: &str,
        widget_dir: &Path,
        manifest: &WidgetManifest,
        spec: &ActionSpec,
        interactive: bool,
    ) -> Result<(), String> {
        // Dev is fully permissive: it bypasses manifest action declarations too.
        if self.mode == SecurityPolicyMode::Dev {
            return Ok(());
        }

        if !manifest.permissions.actions.is_empty()
            && !manifest.permissions.actions.iter().any(|a| a == &spec.id)
        {
            return Err(format!(
                "action `{}` not permitted by [permissions].actions on `{widget_id}`",
                spec.id
            ));
        }

        match &spec.kind {
            ActionKind::Builtin { op } => {
                if matches!(op.as_str(), "os.launch" | "os.empty_recycle_bin" | "os.lock") {
                    self.require_approval(
                        widget_id,
                        &format!("builtin:{op}"),
                        &format!("Invoke elevated OS action `{op}`"),
                        interactive,
                    )?;
                }
                Ok(())
            }
            ActionKind::Emit { .. } | ActionKind::Process => Ok(()),
            ActionKind::Fs { path, .. } => {
                if is_inside_dir(path, widget_dir) && self.mode == SecurityPolicyMode::Balanced {
                    return Ok(());
                }
                let resolved = resolve_source_path(path, Some(widget_dir));
                let declared = manifest
                    .permissions
                    .fs_write
                    .iter()
                    .any(|p| p == path || resolve_source_path(p, Some(widget_dir)) == resolved);
                if !declared {
                    return Err(format!(
                        "widget `{widget_id}` must declare `{path}` under [permissions].fs_write"
                    ));
                }
                self.require_approval(
                    widget_id,
                    &format!("fs_write:{}", resolved.to_string_lossy()),
                    &format!("Modify file `{}`", resolved.display()),
                    interactive,
                )
            }
            ActionKind::Http { url, .. } => {
                if self.mode == SecurityPolicyMode::Balanced && is_localhost_url(url) {
                    return Ok(());
                }
                let host_port = extract_url_host_port(url);
                let declared = manifest
                    .permissions
                    .network
                    .iter()
                    .any(|n| n == url || n == &host_port || n == "*");
                if !declared {
                    return Err(format!(
                        "widget `{widget_id}` must declare `{host_port}` under [permissions].network"
                    ));
                }
                self.require_approval(
                    widget_id,
                    &format!("network:{host_port}"),
                    &format!("HTTP action request to `{url}`"),
                    interactive,
                )
            }
            ActionKind::Command { argv } => {
                if !manifest.permissions.command {
                    return Err(format!(
                        "widget `{widget_id}` must set `[permissions].command = true` to run command actions"
                    ));
                }
                let prog = argv.first().map(String::as_str).unwrap_or("command");
                self.require_approval(
                    widget_id,
                    &format!("command:{prog}"),
                    &format!("Execute command action `{}`", argv.join(" ")),
                    interactive,
                )
            }
        }
    }
}

pub fn is_localhost_url(url: &str) -> bool {
    let Some((scheme, rest)) = url_scheme_and_rest(url) else {
        return false;
    };
    if !matches!(
        scheme.to_ascii_lowercase().as_str(),
        "http" | "https" | "ws" | "wss"
    ) {
        return false;
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    parse_loopback_authority(authority)
}

/// Strict loopback `Origin` authority check: `http`/`https` only, and no
/// userinfo, path, query, fragment, or backslash. Used by the webhook and the
/// showcase server for browser-supplied `Origin` headers.
pub fn is_loopback_http_origin(origin: &str) -> bool {
    let Some((scheme, rest)) = url_scheme_and_rest(origin) else {
        return false;
    };
    if !matches!(scheme.to_ascii_lowercase().as_str(), "http" | "https") {
        return false;
    }
    if rest.is_empty()
        || rest
            .chars()
            .any(|c| matches!(c, '/' | '?' | '#' | '\\' | '@'))
    {
        return false;
    }
    parse_loopback_authority(rest)
}

fn url_scheme_and_rest(url: &str) -> Option<(&str, &str)> {
    let (scheme, rest) = url.split_once("://")?;
    if scheme.is_empty()
        || !scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    {
        return None;
    }
    Some((scheme, rest))
}

/// Accepts exactly `localhost`, `127.0.0.1`, or `[::1]`, optionally followed by
/// one `:` and a numeric `u16` port. Rejects trailing text and backslashes.
fn parse_loopback_authority(authority: &str) -> bool {
    if authority.is_empty() || authority.contains('\\') || authority.contains('@') {
        return false;
    }
    let (host, port) = if let Some(after) = authority.strip_prefix('[') {
        let Some((host, rest)) = after.split_once(']') else {
            return false;
        };
        if host != "::1" {
            return false;
        }
        if rest.is_empty() {
            ("::1", None)
        } else if let Some(p) = rest.strip_prefix(':') {
            ("::1", Some(p))
        } else {
            return false;
        }
    } else {
        match authority.split_once(':') {
            Some((h, p)) => (h, Some(p)),
            None => (authority, None),
        }
    };
    if !matches!(host, "localhost" | "127.0.0.1" | "::1") {
        return false;
    }
    match port {
        None => true,
        Some(p) => {
            !p.is_empty()
                && p.bytes().all(|b| b.is_ascii_digit())
                && p.parse::<u16>().is_ok()
        }
    }
}

fn extract_url_host_port(url: &str) -> String {
    let after_scheme = url
        .split_once("://")
        .map(|(_, r)| r)
        .unwrap_or(url);
    let authority = after_scheme.split(['/', '?', '#']).next().unwrap_or("");
    if authority.contains('\\') {
        return String::new();
    }
    authority
        .rsplit_once('@')
        .map(|(_, h)| h)
        .unwrap_or(authority)
        .to_string()
}

fn normalize_lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                let _ = out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn is_inside_dir(raw_path: &str, widget_dir: &Path) -> bool {
    let resolved = normalize_lexical(&resolve_source_path(raw_path, Some(widget_dir)));
    let base = normalize_lexical(widget_dir);
    resolved.starts_with(base)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lightitup_protocol::{PermissionSpec, RuntimeKind, WindowConfig};

    fn sample_manifest(perms: PermissionSpec) -> WidgetManifest {
        WidgetManifest {
            id: "test-w".into(),
            name: "Test".into(),
            version: "0.1.0".into(),
            runtime: RuntimeKind::Js,
            entry: "src/widget.tsx".into(),
            groups: vec![],
            window: WindowConfig::default(),
            sources: vec![],
            actions: vec![],
            permissions: perms,
            config_schema: BTreeMap::new(),
        }
    }

    #[test]
    fn balanced_allows_local_http_and_bundle_fs_but_blocks_unapproved_external_and_command() {
        let dir = PathBuf::from(r"C:\Widgets\demo");
        let mut engine = PolicyEngine::default();
        let m = sample_manifest(PermissionSpec {
            network: vec!["api.example.com".into()],
            ..Default::default()
        });

        let local_http = SourceSpec::Http {
            id: "local".into(),
            url: "http://127.0.0.1:11434/api/tags".into(),
            method: "GET".into(),
            headers: BTreeMap::new(),
            interval_ms: 3000,
            parser: None,
        };
        assert!(engine.check_source("test-w", &dir, &m, &local_http, false).is_ok());

        let bundle_fs = SourceSpec::Fs {
            id: "notes".into(),
            path: "notes.md".into(),
            parser: "markdown-tasks".into(),
            query: None,
        };
        assert!(engine.check_source("test-w", &dir, &m, &bundle_fs, false).is_ok());

        let ext_http = SourceSpec::Http {
            id: "ext".into(),
            url: "https://api.example.com/v1".into(),
            method: "GET".into(),
            headers: BTreeMap::new(),
            interval_ms: 5000,
            parser: None,
        };
        assert!(engine.check_source("test-w", &dir, &m, &ext_http, false).is_err());

        engine.approve("test-w", "network:api.example.com");
        assert!(engine.check_source("test-w", &dir, &m, &ext_http, false).is_ok());

        let cmd_src = SourceSpec::Command {
            id: "git".into(),
            cmd: vec!["git".into(), "status".into()],
            interval_ms: 5000,
            parser: "raw".into(),
            streaming: false,
        };
        assert!(engine.check_source("test-w", &dir, &m, &cmd_src, false).is_err());
    }

    #[test]
    fn strict_mode_requires_approval_for_fs_write_even_inside_bundle() {
        let dir = PathBuf::from(r"C:\Widgets\demo");
        let mut engine = PolicyEngine::new(SecurityPolicyMode::Strict, BTreeMap::new());
        let m = sample_manifest(PermissionSpec {
            fs_write: vec!["notes.md".into()],
            ..Default::default()
        });
        let action = ActionSpec {
            id: "toggle".into(),
            kind: ActionKind::Fs {
                op: "toggle_markdown_task".into(),
                path: "notes.md".into(),
            },
            params: BTreeMap::new(),
        };
        assert!(engine.check_action("test-w", &dir, &m, &action, false).is_err());

        engine.approve("test-w", r"fs_write:C:\Widgets\demo\notes.md");
        assert!(engine.check_action("test-w", &dir, &m, &action, false).is_ok());

        engine.mode = SecurityPolicyMode::Dev;
        let escape_action = ActionSpec {
            id: "escape".into(),
            kind: ActionKind::Command {
                argv: vec!["powershell".into()],
            },
            params: BTreeMap::new(),
        };
        assert!(engine.check_action("test-w", &dir, &m, &escape_action, false).is_ok());
    }
}
