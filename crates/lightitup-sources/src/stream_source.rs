//! Streaming datasources (`sse` Server-Sent Events and `ws`/`wss` WebSocket) built on Windows
//! inbox `WinHTTP`, with automatic exponential-backoff reconnect and `${secret:...}` URL interpolation.

use std::ffi::c_void;
use std::time::{Duration, Instant};

use chrono::Local;
use lightitup_protocol::{SourceStatus, TopicEnvelope};
use serde_json::{Value, json};
use tokio::sync::{mpsc, watch};
use windows::Win32::Networking::WinHttp::{
    URL_COMPONENTS, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_OPEN_REQUEST_FLAGS, WINHTTP_OPTION_UPGRADE_TO_WEB_SOCKET, WINHTTP_WEB_SOCKET_BUFFER_TYPE,
    WINHTTP_WEB_SOCKET_CLOSE_BUFFER_TYPE, WINHTTP_WEB_SOCKET_SUCCESS_CLOSE_STATUS,
    WINHTTP_WEB_SOCKET_UTF8_FRAGMENT_BUFFER_TYPE, WINHTTP_WEB_SOCKET_UTF8_MESSAGE_BUFFER_TYPE,
    WinHttpCloseHandle, WinHttpConnect, WinHttpCrackUrl, WinHttpOpen, WinHttpOpenRequest,
    WinHttpQueryDataAvailable, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetOption, WinHttpSetTimeouts, WinHttpWebSocketClose, WinHttpWebSocketCompleteUpgrade,
    WinHttpWebSocketReceive,
};
use windows::core::{PCWSTR, PWSTR, w};

use crate::vault::SecretVault;

#[derive(Debug, Clone)]
pub struct StreamMessage {
    pub envelope: TopicEnvelope,
}

struct WinHttpHandle(*mut c_void);

impl Drop for WinHttpHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: Valid WinHTTP / WinHTTP-WebSocket handle owned exclusively by this guard.
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn parse_payload(raw: &str, parser: Option<&str>) -> Value {
    let mode = parser.unwrap_or("auto").trim().to_ascii_lowercase();
    match mode.as_str() {
        "raw" | "text" => json!({ "text": raw }),
        "json" => serde_json::from_str::<Value>(raw).unwrap_or_else(|_| json!({ "text": raw })),
        _ => serde_json::from_str::<Value>(raw).unwrap_or_else(|_| json!({ "text": raw })),
    }
}

fn crack_stream_url(raw_url: &str, is_ws: bool) -> Result<(String, String, u16, bool), String> {
    let normalized = if is_ws {
        if let Some(rest) = raw_url.strip_prefix("wss://") {
            format!("https://{rest}")
        } else if let Some(rest) = raw_url.strip_prefix("ws://") {
            format!("http://{rest}")
        } else {
            raw_url.to_string()
        }
    } else {
        raw_url.to_string()
    };

    let url_wide: Vec<u16> = normalized.encode_utf16().collect();
    let mut host_buf = vec![0u16; 256];
    let mut path_buf = vec![0u16; 2048];
    let mut extra_buf = vec![0u16; 2048];

    let mut comps = URL_COMPONENTS {
        dwStructSize: std::mem::size_of::<URL_COMPONENTS>() as u32,
        lpszHostName: PWSTR(host_buf.as_mut_ptr()),
        dwHostNameLength: host_buf.len() as u32,
        lpszUrlPath: PWSTR(path_buf.as_mut_ptr()),
        dwUrlPathLength: path_buf.len() as u32,
        lpszExtraInfo: PWSTR(extra_buf.as_mut_ptr()),
        dwExtraInfoLength: extra_buf.len() as u32,
        ..Default::default()
    };

    // SAFETY: Stack-sized UTF-16 output buffers passed to `WinHttpCrackUrl`.
    unsafe {
        WinHttpCrackUrl(&url_wide, 0, &mut comps)
            .map_err(|e| format!("invalid stream URL `{raw_url}`: {e}"))?;
    }

    let host = String::from_utf16_lossy(&host_buf[..comps.dwHostNameLength as usize]);
    let mut object = String::from_utf16_lossy(&path_buf[..comps.dwUrlPathLength as usize]);
    let extra = String::from_utf16_lossy(&extra_buf[..comps.dwExtraInfoLength as usize]);
    if object.is_empty() {
        object.push('/');
    }
    object.push_str(&extra);
    let is_tls = comps.nScheme.0 == 2 || raw_url.starts_with("wss://");
    Ok((host, object, comps.nPort, is_tls))
}

fn is_websocket_protocol(protocol: &str, url: &str) -> bool {
    let p = protocol.trim().to_ascii_lowercase();
    if p == "sse" {
        return false;
    }
    p == "ws" || p == "wss" || url.starts_with("ws://") || url.starts_with("wss://")
}

/// Runs a blocking single-connection WebSocket or SSE session, invoking `on_event` per message
/// until disconnected, timed out (`max_wait_ms`), or `shutdown` flips to `true`.
fn run_stream_session<F>(
    topic: &str,
    url: &str,
    protocol: &str,
    parser: Option<&str>,
    max_wait_ms: Option<u64>,
    shutdown: Option<&watch::Receiver<bool>>,
    mut on_event: F,
) -> Result<(), String>
where
    F: FnMut(TopicEnvelope) -> bool,
{
    let use_ws = is_websocket_protocol(protocol, url);
    let (host, object, port, is_tls) = crack_stream_url(url, use_ws)?;
    let start_all = Instant::now();

    // SAFETY: Standard WinHTTP session/request lifecycle wrapped with RAII `WinHttpHandle`.
    unsafe {
        let session = WinHttpHandle(WinHttpOpen(
            w!("LightItUp/0.1"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ));
        if session.0.is_null() {
            return Err("WinHttpOpen failed".into());
        }
        let recv_timeout = max_wait_ms.unwrap_or(5000).clamp(500, 15000) as i32;
        let _ = WinHttpSetTimeouts(session.0, 3000, 3000, 3000, recv_timeout);

        let host_w = to_wide_null(&host);
        let connect = WinHttpHandle(WinHttpConnect(session.0, PCWSTR(host_w.as_ptr()), port, 0));
        if connect.0.is_null() {
            return Err(format!("WinHttpConnect failed for `{host}:{port}`"));
        }

        let obj_w = to_wide_null(&object);
        let flags = if is_tls {
            WINHTTP_FLAG_SECURE
        } else {
            WINHTTP_OPEN_REQUEST_FLAGS(0)
        };
        let request = WinHttpHandle(WinHttpOpenRequest(
            connect.0,
            w!("GET"),
            PCWSTR(obj_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        ));
        if request.0.is_null() {
            return Err("WinHttpOpenRequest failed".into());
        }

        if use_ws {
            let close_ws = |h: *mut c_void| {
                let _ = WinHttpWebSocketClose(
                    h,
                    WINHTTP_WEB_SOCKET_SUCCESS_CLOSE_STATUS.0 as u16,
                    None,
                    0,
                );
            };
            // Request HTTP -> WebSocket upgrade on `request`.
            WinHttpSetOption(Some(request.0), WINHTTP_OPTION_UPGRADE_TO_WEB_SOCKET, None)
                .map_err(|e| format!("WinHttpSetOption(UPGRADE_TO_WEB_SOCKET) failed: {e}"))?;
            WinHttpSendRequest(request.0, None, None, 0, 0, 0)
                .map_err(|e| format!("WebSocket SendRequest failed: {e}"))?;
            WinHttpReceiveResponse(request.0, std::ptr::null_mut())
                .map_err(|e| format!("WebSocket ReceiveResponse failed: {e}"))?;

            let ws = WinHttpHandle(WinHttpWebSocketCompleteUpgrade(request.0, Some(0)));
            if ws.0.is_null() {
                return Err("WinHttpWebSocketCompleteUpgrade failed".into());
            }
            drop(request);

            let mut msg_buf = Vec::<u8>::new();
            let mut chunk = vec![0u8; 8192];
            loop {
                if shutdown.is_some_and(|s| *s.borrow()) {
                    close_ws(ws.0);
                    return Ok(());
                }
                if let Some(limit) = max_wait_ms
                    && start_all.elapsed().as_millis() as u64 >= limit
                {
                    close_ws(ws.0);
                    return Err(format!("stream timed out after {limit} ms"));
                }

                let mut read = 0u32;
                let mut buf_type = WINHTTP_WEB_SOCKET_BUFFER_TYPE(0);
                let hr = WinHttpWebSocketReceive(
                    ws.0,
                    chunk.as_mut_ptr().cast(),
                    chunk.len() as u32,
                    &mut read,
                    &mut buf_type,
                );
                if hr != 0 {
                    return Err(format!("WinHttpWebSocketReceive error {hr}"));
                }
                if buf_type == WINHTTP_WEB_SOCKET_CLOSE_BUFFER_TYPE {
                    close_ws(ws.0);
                    return Err("WebSocket closed by server".into());
                }

                msg_buf.extend_from_slice(&chunk[..read as usize]);
                if buf_type == WINHTTP_WEB_SOCKET_UTF8_MESSAGE_BUFFER_TYPE
                    || (buf_type != WINHTTP_WEB_SOCKET_UTF8_FRAGMENT_BUFFER_TYPE && read > 0)
                {
                    let text = String::from_utf8_lossy(&msg_buf).into_owned();
                    msg_buf.clear();
                    let env = TopicEnvelope {
                        topic: topic.to_string(),
                        status: SourceStatus::Ok,
                        updated_at_ms: Local::now().timestamp_millis(),
                        latency_ms: start_all.elapsed().as_millis() as u64,
                        data: parse_payload(&text, parser),
                        error: None,
                    };
                    if !on_event(env) {
                        close_ws(ws.0);
                        return Ok(());
                    }
                }
            }
        } else {
            // SSE mode (`Accept: text/event-stream`).
            let headers_w: Vec<u16> = "Accept: text/event-stream\r\nCache-Control: no-cache\r\n"
                .encode_utf16()
                .collect();
            WinHttpSendRequest(request.0, Some(&headers_w), None, 0, 0, 0)
                .map_err(|e| format!("SSE SendRequest failed: {e}"))?;
            WinHttpReceiveResponse(request.0, std::ptr::null_mut())
                .map_err(|e| format!("SSE ReceiveResponse failed: {e}"))?;

            let mut line_buf = String::new();
            let mut event_name: Option<String> = None;
            let mut data_lines = Vec::<String>::new();

            loop {
                if shutdown.is_some_and(|s| *s.borrow()) {
                    return Ok(());
                }
                if let Some(limit) = max_wait_ms
                    && start_all.elapsed().as_millis() as u64 >= limit
                {
                    return Err(format!("SSE stream timed out after {limit} ms"));
                }

                let mut avail = 0u32;
                WinHttpQueryDataAvailable(request.0, &mut avail)
                    .map_err(|e| format!("SSE QueryDataAvailable failed: {e}"))?;
                if avail == 0 {
                    // Flush trailing buffered SSE frame if connection closed cleanly.
                    if !data_lines.is_empty() {
                        let payload = data_lines.join("\n");
                        let mut data = parse_payload(&payload, parser);
                        if let Some(ev) = event_name.take()
                            && let Some(obj) = data.as_object_mut()
                        {
                            obj.entry("event").or_insert(Value::String(ev));
                        }
                        let _ = on_event(TopicEnvelope {
                            topic: topic.to_string(),
                            status: SourceStatus::Ok,
                            updated_at_ms: Local::now().timestamp_millis(),
                            latency_ms: start_all.elapsed().as_millis() as u64,
                            data,
                            error: None,
                        });
                        return Ok(());
                    }
                    return Err("SSE stream ended".into());
                }

                let mut buf = vec![0u8; (avail as usize).clamp(1, 65536)];
                let mut read = 0u32;
                WinHttpReadData(request.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut read)
                    .map_err(|e| format!("SSE ReadData failed: {e}"))?;
                if read == 0 {
                    return Err("SSE stream EOF".into());
                }

                line_buf.push_str(&String::from_utf8_lossy(&buf[..read as usize]));
                while let Some(pos) = line_buf.find('\n') {
                    let line = line_buf[..pos].trim_end_matches('\r').to_string();
                    line_buf.drain(..=pos);

                    if line.is_empty() {
                        if !data_lines.is_empty() {
                            let payload = data_lines.join("\n");
                            data_lines.clear();
                            let mut data = parse_payload(&payload, parser);
                            if let Some(ev) = event_name.take()
                                && let Some(obj) = data.as_object_mut()
                            {
                                obj.entry("event").or_insert(Value::String(ev));
                            }
                            let env = TopicEnvelope {
                                topic: topic.to_string(),
                                status: SourceStatus::Ok,
                                updated_at_ms: Local::now().timestamp_millis(),
                                latency_ms: start_all.elapsed().as_millis() as u64,
                                data,
                                error: None,
                            };
                            if !on_event(env) {
                                return Ok(());
                            }
                        } else {
                            event_name = None;
                        }
                    } else if let Some(ev) = line.strip_prefix("event:") {
                        event_name = Some(ev.trim().to_string());
                    } else if let Some(d) = line.strip_prefix("data:") {
                        data_lines.push(d.trim_start().to_string());
                    }
                }
            }
        }
    }
}

/// Tests a `stream` datasource (`ws`, `wss`, or `sse`) standalone by reading the first message
/// within `timeout_ms`, resolving any `${secret:...}` tokens via `vault`.
pub fn test_stream_source(
    topic: &str,
    url: &str,
    protocol: &str,
    parser: Option<&str>,
    timeout_ms: u64,
    vault: Option<&SecretVault>,
) -> TopicEnvelope {
    let start = Instant::now();
    let now_ms = Local::now().timestamp_millis();
    let resolved_url = if let Some(v) = vault {
        match v.interpolate(url) {
            Ok(u) => u,
            Err(err) => {
                return TopicEnvelope {
                    topic: topic.into(),
                    status: SourceStatus::Error,
                    updated_at_ms: now_ms,
                    latency_ms: start.elapsed().as_millis() as u64,
                    data: Value::Null,
                    error: Some(err),
                };
            }
        }
    } else {
        url.to_string()
    };

    let mut captured: Option<TopicEnvelope> = None;
    let res = run_stream_session(
        topic,
        &resolved_url,
        protocol,
        parser,
        Some(timeout_ms.max(500)),
        None,
        |env| {
            captured = Some(env);
            false
        },
    );

    if let Some(env) = captured {
        env
    } else {
        TopicEnvelope {
            topic: topic.into(),
            status: SourceStatus::Error,
            updated_at_ms: Local::now().timestamp_millis(),
            latency_ms: start.elapsed().as_millis() as u64,
            data: Value::Null,
            error: res.err().or_else(|| Some("no stream message received".into())),
        }
    }
}

/// Spawns a persistent background stream worker (`ws`/`wss` or `sse`) with automatic
/// exponential-backoff reconnection until `shutdown_rx` signals `true`.
pub fn spawn_stream_task(
    topic: String,
    raw_url: String,
    protocol: String,
    parser: Option<String>,
    resolved_url_override: Option<String>,
    tx: mpsc::UnboundedSender<StreamMessage>,
    shutdown_rx: watch::Receiver<bool>,
) {
    tokio::spawn(async move {
        let url = resolved_url_override.unwrap_or(raw_url);
        let mut backoff_ms = 500u64;

        loop {
            if *shutdown_rx.borrow() {
                break;
            }

            let t = topic.clone();
            let u = url.clone();
            let p = protocol.clone();
            let pr = parser.clone();
            let tx_clone = tx.clone();
            let sd_clone = shutdown_rx.clone();

            let res = tokio::task::spawn_blocking(move || {
                run_stream_session(
                    &t,
                    &u,
                    &p,
                    pr.as_deref(),
                    None,
                    Some(&sd_clone),
                    |env| tx_clone.send(StreamMessage { envelope: env }).is_ok(),
                )
            })
            .await;

            if *shutdown_rx.borrow() {
                break;
            }

            let err_msg = match res {
                Ok(Ok(())) => break,
                Ok(Err(e)) => e,
                Err(e) => format!("stream worker panicked: {e}"),
            };

            let _ = tx.send(StreamMessage {
                envelope: TopicEnvelope {
                    topic: topic.clone(),
                    status: SourceStatus::Error,
                    updated_at_ms: Local::now().timestamp_millis(),
                    latency_ms: 0,
                    data: Value::Null,
                    error: Some(err_msg),
                },
            });

            let mut sd_wait = shutdown_rx.clone();
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_millis(backoff_ms)) => {}
                _ = sd_wait.changed() => {
                    if *sd_wait.borrow() {
                        break;
                    }
                }
            }
            backoff_ms = (backoff_ms * 2).min(15_000);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    #[test]
    fn receives_sse_event_from_local_server() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind SSE test port");
        let addr = listener.local_addr().unwrap();

        let srv = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut req = [0u8; 1024];
                let _ = stream.read(&mut req);
                let resp = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\nevent: token\ndata: {\"chunk\":\"hello-sse\"}\n\n";
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
            }
        });

        let url = format!("http://127.0.0.1:{}/events", addr.port());
        let env = test_stream_source("sse-test", &url, "sse", Some("json"), 2000, None);
        let _ = srv.join();

        assert_eq!(env.status, SourceStatus::Ok, "err: {:?}", env.error);
        assert_eq!(env.data["chunk"], "hello-sse");
        assert_eq!(env.data["event"], "token");
    }

    #[test]
    fn receives_websocket_message_from_local_rfc6455_server() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind WS test port");
        let addr = listener.local_addr().unwrap();

        let srv = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 2048];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let key = req
                    .lines()
                    .find_map(|l| {
                        let lower = l.to_ascii_lowercase();
                        if lower.starts_with("sec-websocket-key:") {
                            Some(l.split_once(':')?.1.trim().to_string())
                        } else {
                            None
                        }
                    })
                    .unwrap_or_default();
                let accept = rfc6455_accept_key(&key);
                let handshake = format!(
                    "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
                );
                let _ = stream.write_all(handshake.as_bytes());

                // Unmasked server-to-client UTF-8 text frame: {"ok":true}
                let payload = br#"{"ok":true,"msg":"ws-hi"}"#;
                let mut frame = vec![0x81u8, payload.len() as u8];
                frame.extend_from_slice(payload);
                let _ = stream.write_all(&frame);
                let _ = stream.flush();
                std::thread::sleep(Duration::from_millis(80));
            }
        });

        let url = format!("ws://127.0.0.1:{}/ws", addr.port());
        let env = test_stream_source("ws-test", &url, "ws", Some("json"), 2000, None);
        let _ = srv.join();

        assert_eq!(env.status, SourceStatus::Ok, "err: {:?}", env.error);
        assert_eq!(env.data["ok"], true);
        assert_eq!(env.data["msg"], "ws-hi");
    }

    /// Minimal pure-Rust SHA-1 + Base64 for the RFC 6455 test server handshake (Zero extra deps).
    fn rfc6455_accept_key(client_key: &str) -> String {
        let mut data = client_key.as_bytes().to_vec();
        data.extend_from_slice(b"258EAFA5-E914-47DA-95CA-C5AB0DC85B11");
        let bit_len = (data.len() as u64) * 8;
        data.push(0x80);
        while (data.len() % 64) != 56 {
            data.push(0);
        }
        data.extend_from_slice(&bit_len.to_be_bytes());

        let mut h = [0x67452301u32, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
        for chunk in data.chunks_exact(64) {
            let mut w = [0u32; 80];
            for i in 0..16 {
                w[i] = u32::from_be_bytes(chunk[i * 4..i * 4 + 4].try_into().unwrap());
            }
            for i in 16..80 {
                w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
            }
            let [mut a, mut b, mut c, mut d, mut e] = h;
            for (i, &wi) in w.iter().enumerate() {
                let (f, k) = match i {
                    0..=19 => ((b & c) | ((!b) & d), 0x5A827999u32),
                    20..=39 => (b ^ c ^ d, 0x6ED9EBA1u32),
                    40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDCu32),
                    _ => (b ^ c ^ d, 0xCA62C1D6u32),
                };
                let temp = a
                    .rotate_left(5)
                    .wrapping_add(f)
                    .wrapping_add(e)
                    .wrapping_add(k)
                    .wrapping_add(wi);
                e = d;
                d = c;
                c = b.rotate_left(30);
                b = a;
                a = temp;
            }
            h[0] = h[0].wrapping_add(a);
            h[1] = h[1].wrapping_add(b);
            h[2] = h[2].wrapping_add(c);
            h[3] = h[3].wrapping_add(d);
            h[4] = h[4].wrapping_add(e);
        }
        let digest: Vec<u8> = h.iter().flat_map(|x| x.to_be_bytes()).collect();
        lightitup_protocol::encode_b64(&digest)
    }
}
