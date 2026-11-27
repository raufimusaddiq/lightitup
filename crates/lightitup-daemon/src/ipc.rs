use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use lightitup_protocol::{RpcRequest, RpcResponse};
use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::windows::named_pipe::{ClientOptions, ServerOptions};
use tokio::sync::watch;
use windows::Win32::Foundation::ERROR_PIPE_BUSY;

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
    let mut server = ServerOptions::new()
        .first_pipe_instance(true)
        .create(&pipe_name)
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
                server = ServerOptions::new()
                    .create(&pipe_name)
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
