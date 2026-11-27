use std::ffi::c_void;
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use lightitup_protocol::{RpcRequest, RpcResponse};
use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeServer, ServerOptions};
use tokio::sync::watch;
use windows::Win32::Foundation::{CloseHandle, ERROR_PIPE_BUSY, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{
    GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
    TokenUser,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::{BOOL, PCWSTR, PWSTR};

use crate::DaemonError;

/// Async client for calling JSON-RPC methods on `lightitup-daemon` over Windows Named Pipes.
pub struct PipeClient {
    pipe_name: String,
}

impl PipeClient {
    pub fn new(pipe_name: impl Into<String>) -> Self {
        Self {
            pipe_name: pipe_name.into(),
        }
    }

    pub async fn call(&self, method: &str, params: Value) -> Result<Value, DaemonError> {
        let mut attempts = 0usize;
        let client = loop {
            match ClientOptions::new().open(&self.pipe_name) {
                Ok(c) => break c,
                Err(err) if err.raw_os_error() == Some(ERROR_PIPE_BUSY.0 as i32) && attempts < 20 => {
                    attempts += 1;
                    tokio::time::sleep(Duration::from_millis(25)).await;
                }
                Err(err) => {
                    return Err(DaemonError::Ipc(format!(
                        "failed to connect to daemon pipe `{}`: {err}",
                        self.pipe_name
                    )));
                }
            }
        };

        let req = RpcRequest {
            id: 1,
            method: method.to_string(),
            params,
        };
        let mut line = serde_json::to_string(&req)?;
        line.push('\n');

        let (reader, mut writer) = tokio::io::split(client);
        writer.write_all(line.as_bytes()).await?;
        writer.flush().await?;

        let mut buf_reader = BufReader::new(reader);
        let mut resp_line = String::new();
        let n = buf_reader.read_line(&mut resp_line).await?;
        if n == 0 {
            return Err(DaemonError::Ipc("daemon closed IPC pipe without response".into()));
        }

        let resp: RpcResponse = serde_json::from_str(resp_line.trim())?;
        if resp.ok {
            Ok(resp.result.unwrap_or(Value::Null))
        } else {
            Err(DaemonError::Rpc(
                resp.error.unwrap_or_else(|| "unknown RPC error".into()),
            ))
        }
    }

    /// Convenience synchronous wrapper for CLI commands.
    pub fn call_blocking(&self, method: &str, params: Value) -> Result<Value, DaemonError> {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        rt.block_on(self.call(method, params))
    }
}

struct HandleGuard(HANDLE);

impl Drop for HandleGuard {
    fn drop(&mut self) {
        if !self.0.0.is_null() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

struct LocalFreeGuard(*mut c_void);

impl Drop for LocalFreeGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: Buffer allocated by Win32 (`ConvertSidToStringSidW` / `ConvertStringSecurityDescriptorToSecurityDescriptorW`).
            unsafe {
                let _ = LocalFree(Some(HLOCAL(self.0)));
            }
        }
    }
}

fn current_user_sid_string() -> Option<String> {
    // SAFETY: Standard read-only token user SID lookup with RAII guards.
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).ok()?;
        let _token_guard = HandleGuard(token);

        let mut needed = 0u32;
        let _ = GetTokenInformation(token, TokenUser, None, 0, &mut needed);
        if needed == 0 {
            return None;
        }
        let mut buf = vec![0u8; needed as usize];
        GetTokenInformation(
            token,
            TokenUser,
            Some(buf.as_mut_ptr().cast()),
            needed,
            &mut needed,
        )
        .ok()?;
        let user = &*(buf.as_ptr().cast::<TOKEN_USER>());
        let mut str_sid = PWSTR::null();
        ConvertSidToStringSidW(user.User.Sid, &mut str_sid).ok()?;
        let _sid_guard = LocalFreeGuard(str_sid.0.cast());
        str_sid.to_string().ok()
    }
}

fn build_pipe_security_descriptor() -> Option<LocalFreeGuard> {
    let sddl = match current_user_sid_string() {
        Some(sid) => format!("D:P(A;;GA;;;{sid})(A;;GA;;;SY)"),
        None => "D:P(A;;GA;;;OW)(A;;GA;;;SY)".to_string(),
    };
    let wide: Vec<u16> = sddl.encode_utf16().chain(std::iter::once(0)).collect();
    let mut sd = PSECURITY_DESCRIPTOR::default();
    // SAFETY: SDDL conversion yields a self-contained security descriptor freed via `LocalFreeGuard`.
    unsafe {
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(
            PCWSTR(wide.as_ptr()),
            SDDL_REVISION_1,
            &mut sd,
            None,
        )
        .is_ok()
            && !sd.0.is_null()
        {
            Some(LocalFreeGuard(sd.0))
        } else {
            None
        }
    }
}

fn create_hardened_pipe_server(
    pipe_name: &str,
    first: bool,
) -> Result<NamedPipeServer, std::io::Error> {
    let mut opts = ServerOptions::new();
    opts.reject_remote_clients(true);
    if first {
        opts.first_pipe_instance(true);
    }
    if let Some(sd_guard) = build_pipe_security_descriptor() {
        let mut sa = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: sd_guard.0,
            bInheritHandle: BOOL(0),
        };
        // SAFETY: `sa` points to a live protected current-user+SYSTEM `SECURITY_DESCRIPTOR`.
        unsafe { opts.create_with_security_attributes_raw(pipe_name, (&mut sa as *mut SECURITY_ATTRIBUTES).cast()) }
    } else {
        opts.create(pipe_name)
    }
}

/// Runs the multi-client Named Pipe JSON-RPC accept loop until `shutdown_rx` signals `true`.
pub async fn serve_named_pipe<F, Fut>(
    pipe_name: String,
    handler: Arc<F>,
    mut shutdown_rx: watch::Receiver<bool>,
) -> Result<(), DaemonError>
where
    F: Fn(RpcRequest) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = RpcResponse> + Send + 'static,
{
    let mut server = create_hardened_pipe_server(&pipe_name, true)
        .map_err(|e| DaemonError::Ipc(format!("failed to create pipe `{pipe_name}`: {e}")))?;

    loop {
        tokio::select! {
            _ = shutdown_rx.changed() => {
                if *shutdown_rx.borrow() {
                    break;
                }
            }
            connect_res = server.connect() => {
                connect_res.map_err(|e| DaemonError::Ipc(format!("pipe accept failed: {e}")))?;
                let connected = server;

                // Immediately allocate the next pipe instance so concurrent clients never block.
                server = create_hardened_pipe_server(&pipe_name, false)
                    .map_err(|e| DaemonError::Ipc(format!("failed to recreate pipe `{pipe_name}`: {e}")))?;

                let handler_clone = Arc::clone(&handler);
                tokio::spawn(async move {
                    let (reader, mut writer) = tokio::io::split(connected);
                    let mut lines = BufReader::new(reader).lines();
                    while let Ok(Some(line)) = lines.next_line().await {
                        let trimmed = line.trim();
                        if trimmed.is_empty() {
                            continue;
                        }
                        let resp = match serde_json::from_str::<RpcRequest>(trimmed) {
                            Ok(req) => handler_clone(req).await,
                            Err(err) => RpcResponse {
                                id: 0,
                                ok: false,
                                result: None,
                                error: Some(format!("invalid JSON-RPC request: {err}")),
                            },
                        };
                        if let Ok(mut out) = serde_json::to_string(&resp) {
                            out.push('\n');
                            if writer.write_all(out.as_bytes()).await.is_err() {
                                break;
                            }
                            let _ = writer.flush().await;
                        }
                    }
                });
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_current_user_dacl_security_descriptor_cleanly() {
        let sid = current_user_sid_string().expect("current user SID should resolve");
        assert!(sid.starts_with("S-1-"));
        let sd = build_pipe_security_descriptor().expect("hardened SDDL security descriptor");
        assert!(!sd.0.is_null());
    }
}
