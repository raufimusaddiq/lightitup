//! Hardened localhost-only HTTP webhook (`127.0.0.1` bind, bearer token auth, `Origin` validation)
//! for pushing JSON payloads onto daemon datasource topics (`POST /push/<topic>`).

use std::net::SocketAddr;
use std::sync::Arc;

use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::{mpsc, watch};
use tracing::info;

use crate::DaemonError;
use crate::policy::is_localhost_url;

#[derive(Debug, Clone)]
pub struct WebhookPush {
    pub topic: String,
    pub data: Value,
    pub ttl_ms: Option<u64>,
}

/// Evaluates a single raw HTTP request for `POST /push/<topic>` against bearer token and `Origin`.
pub fn handle_webhook_http_request(
    raw: &str,
    expected_token: &str,
) -> (&'static str, String, Option<WebhookPush>) {
    let Some((head, body)) = raw.split_once("\r\n\r\n") else {
        return ("400 Bad Request", r#"{"error":"malformed HTTP request"}"#.into(), None);
    };
    let mut lines = head.lines();
    let req_line = lines.next().unwrap_or("");
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("");

    let mut auth_ok = false;
    let mut origin_bad = false;
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim();
            if key == "authorization" && val == format!("Bearer {expected_token}") {
                auth_ok = true;
            }
            // Validate the full authority: a prefix check would accept
            // `http://localhost.attacker.com` / `http://127.0.0.1.attacker.com`.
            if key == "origin" && !is_localhost_url(val) {
                origin_bad = true;
            }
        }
    }

    if origin_bad {
        return ("403 Forbidden", r#"{"error":"invalid origin"}"#.into(), None);
    }
    if !auth_ok {
        return ("401 Unauthorized", r#"{"error":"missing or invalid bearer token"}"#.into(), None);
    }
    if !method.eq_ignore_ascii_case("POST") {
        return ("405 Method Not Allowed", r#"{"error":"expected POST"}"#.into(), None);
    }

    let (path_only, query) = path.split_once('?').unwrap_or((path, ""));
    let Some(topic) = path_only.strip_prefix("/push/").filter(|s| !s.is_empty()) else {
        return ("404 Not Found", r#"{"error":"expected POST /push/<topic>"}"#.into(), None);
    };

    let ttl_ms = query.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=')?;
        if k == "ttlMs" || k == "ttl_ms" {
            v.parse::<u64>().ok()
        } else {
            None
        }
    });

    let Ok(data) = serde_json::from_str::<Value>(body.trim()) else {
        return ("400 Bad Request", r#"{"error":"invalid JSON body"}"#.into(), None);
    };

    let push = WebhookPush {
        topic: topic.to_string(),
        data,
        ttl_ms,
    };
    (
        "200 OK",
        serde_json::json!({ "pushed": true, "topic": topic, "ttlMs": ttl_ms }).to_string(),
        Some(push),
    )
}

/// Runs the localhost-only HTTP webhook server until `shutdown_rx` signals `true`.
pub async fn serve_webhook_http(
    addr: SocketAddr,
    bearer_token: String,
    tx: mpsc::UnboundedSender<WebhookPush>,
    mut shutdown_rx: watch::Receiver<bool>,
) -> Result<(), DaemonError> {
    if !addr.ip().is_loopback() {
        return Err(DaemonError::Ipc(
            "webhook HTTP listener refuses non-loopback bind addresses (use 127.0.0.1)".into(),
        ));
    }
    let listener = TcpListener::bind(addr)
        .await
        .map_err(|e| DaemonError::Ipc(format!("failed to bind webhook on {addr}: {e}")))?;
    let token = Arc::new(bearer_token);
    info!("LightItUp push webhook listening on http://{addr}/push/<topic>");

    loop {
        tokio::select! {
            _ = shutdown_rx.changed() => {
                if *shutdown_rx.borrow() {
                    break;
                }
            }
            accept_res = listener.accept() => {
                let Ok((mut socket, _)) = accept_res else {
                    break;
                };
                let token = Arc::clone(&token);
                let tx = tx.clone();
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 65536];
                    let Ok(n) = socket.read(&mut buf).await else {
                        return;
                    };
                    if n == 0 {
                        return;
                    }
                    let raw = String::from_utf8_lossy(&buf[..n]);
                    let (status, resp_body, push) = handle_webhook_http_request(&raw, &token);
                    if let Some(p) = push {
                        let _ = tx.send(p);
                    }
                    let resp = format!(
                        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        resp_body.len(),
                        resp_body
                    );
                    let _ = socket.write_all(resp.as_bytes()).await;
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
    fn enforces_bearer_auth_origin_and_pushes_valid_topic() {
        let bad_auth = "POST /push/ci.build HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n{\"ok\":true}";
        let (st1, _, p1) = handle_webhook_http_request(bad_auth, "secret-1");
        assert_eq!(st1, "401 Unauthorized");
        assert!(p1.is_none());

        let bad_origin = "POST /push/ci.build HTTP/1.1\r\nOrigin: https://evil.example\r\nAuthorization: Bearer secret-1\r\n\r\n{\"ok\":true}";
        let (st2, _, p2) = handle_webhook_http_request(bad_origin, "secret-1");
        assert_eq!(st2, "403 Forbidden");
        assert!(p2.is_none());

        let valid = "POST /push/ci.build?ttlMs=5000 HTTP/1.1\r\nOrigin: http://127.0.0.1:7777\r\nAuthorization: Bearer secret-1\r\n\r\n{\"state\":\"passing\"}";
        let (st3, _, p3) = handle_webhook_http_request(valid, "secret-1");
        assert_eq!(st3, "200 OK");
        let p = p3.expect("valid push");
        assert_eq!(p.topic, "ci.build");
        assert_eq!(p.ttl_ms, Some(5000));
        assert_eq!(p.data["state"], "passing");
    }
}
