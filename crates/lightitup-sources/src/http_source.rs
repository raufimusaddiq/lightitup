use std::collections::{BTreeMap, HashMap};
use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use chrono::Local;
use lightitup_protocol::{SourceStatus, TopicEnvelope};
use serde_json::{Value, json};
use windows::Win32::Networking::WinHttp::{
    URL_COMPONENTS, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_OPEN_REQUEST_FLAGS, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_RAW_HEADERS_CRLF,
    WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect, WinHttpCrackUrl, WinHttpOpen,
    WinHttpOpenRequest, WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData,
    WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
};
use windows::core::{PCWSTR, PWSTR, w};

use crate::vault::SecretVault;

#[derive(Clone)]
struct CachedHttpEntry {
    etag: String,
    body: String,
}

fn etag_cache() -> &'static Mutex<HashMap<String, CachedHttpEntry>> {
    static CACHE: OnceLock<Mutex<HashMap<String, CachedHttpEntry>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

struct WinHttpHandle(*mut c_void);

impl Drop for WinHttpHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: Valid WinHTTP handle owned exclusively by this guard.
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Performs an HTTP/HTTPS request using Windows inbox `WinHTTP`, resolving any `${secret:KEY}`
/// placeholders inside URL and headers via `vault` (if provided) right before dispatch.
pub fn fetch_http_source_with_vault(
    topic: &str,
    url: &str,
    method: &str,
    headers: &BTreeMap<String, String>,
    parser: Option<&str>,
    vault: Option<&SecretVault>,
) -> TopicEnvelope {
    let start = Instant::now();
    let now_ms = Local::now().timestamp_millis();

    let (resolved_url, resolved_headers) = if let Some(v) = vault {
        let u = match v.interpolate(url) {
            Ok(s) => s,
            Err(err) => {
                return TopicEnvelope {
                    topic: topic.to_string(),
                    status: SourceStatus::Error,
                    updated_at_ms: now_ms,
                    latency_ms: start.elapsed().as_millis() as u64,
                    data: Value::Null,
                    error: Some(err),
                };
            }
        };
        let mut h = BTreeMap::new();
        for (k, val) in headers {
            match v.interpolate(val) {
                Ok(resolved) => {
                    h.insert(k.clone(), resolved);
                }
                Err(err) => {
                    return TopicEnvelope {
                        topic: topic.to_string(),
                        status: SourceStatus::Error,
                        updated_at_ms: now_ms,
                        latency_ms: start.elapsed().as_millis() as u64,
                        data: Value::Null,
                        error: Some(err),
                    };
                }
            }
        }
        (u, h)
    } else {
        (url.to_string(), headers.clone())
    };

    let is_get = method.trim().is_empty() || method.trim().eq_ignore_ascii_case("GET");
    let mut request_headers = resolved_headers;
    if is_get
        && !request_headers.contains_key("If-None-Match")
        && let Ok(cache) = etag_cache().lock()
        && let Some(cached) = cache.get(&resolved_url)
    {
        request_headers.insert("If-None-Match".into(), cached.etag.clone());
    }

    match fetch_http_raw(&resolved_url, method, &request_headers) {
        Ok((mut status_code, mut body, resp_etag)) => {
            if status_code == 304
                && is_get
                && let Ok(cache) = etag_cache().lock()
                && let Some(cached) = cache.get(&resolved_url)
            {
                body = cached.body.clone();
                status_code = 200;
            } else if (200..300).contains(&status_code)
                && is_get
                && let Some(etag) = resp_etag
                && let Ok(mut cache) = etag_cache().lock()
            {
                if cache.len() > 256 {
                    cache.clear();
                }
                cache.insert(
                    resolved_url.clone(),
                    CachedHttpEntry {
                        etag,
                        body: body.clone(),
                    },
                );
            }
            let parser_kind = parser.unwrap_or("auto").trim().to_ascii_lowercase();
            let data = match parser_kind.as_str() {
                "raw" | "text" => json!({ "status": status_code, "text": body }),
                "json" => match serde_json::from_str::<Value>(&body) {
                    Ok(v) => v,
                    Err(err) => {
                        return TopicEnvelope {
                            topic: topic.to_string(),
                            status: SourceStatus::Error,
                            updated_at_ms: now_ms,
                            latency_ms: start.elapsed().as_millis() as u64,
                            data: json!({ "status": status_code }),
                            error: Some(format!("HTTP {status_code} invalid JSON: {err}")),
                        };
                    }
                },
                _ => serde_json::from_str::<Value>(&body)
                    .unwrap_or_else(|_| json!({ "status": status_code, "text": body })),
            };

            let status = if (200..300).contains(&status_code) {
                SourceStatus::Ok
            } else {
                SourceStatus::Error
            };
            let error = if status == SourceStatus::Ok {
                None
            } else {
                Some(format!("HTTP status {status_code}"))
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
        Err(err) => TopicEnvelope {
            topic: topic.to_string(),
            status: SourceStatus::Error,
            updated_at_ms: now_ms,
            latency_ms: start.elapsed().as_millis() as u64,
            data: Value::Null,
            error: Some(err),
        },
    }
}

/// Performs an HTTP/HTTPS request without secret vault resolution.
pub fn fetch_http_source(
    topic: &str,
    url: &str,
    method: &str,
    headers: &BTreeMap<String, String>,
    parser: Option<&str>,
) -> TopicEnvelope {
    fetch_http_source_with_vault(topic, url, method, headers, parser, None)
}

fn fetch_http_raw(
    url: &str,
    method: &str,
    headers: &BTreeMap<String, String>,
) -> Result<(u32, String, Option<String>), String> {
    let url_wide: Vec<u16> = url.encode_utf16().collect();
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

    // SAFETY: Valid URL slice and stack-sized UTF-16 output buffers.
    unsafe {
        WinHttpCrackUrl(&url_wide, 0, &mut comps).map_err(|e| format!("invalid URL `{url}`: {e}"))?;
    }

    let host = String::from_utf16_lossy(&host_buf[..comps.dwHostNameLength as usize]);
    let mut object = String::from_utf16_lossy(&path_buf[..comps.dwUrlPathLength as usize]);
    let extra = String::from_utf16_lossy(&extra_buf[..comps.dwExtraInfoLength as usize]);
    if object.is_empty() {
        object.push('/');
    }
    object.push_str(&extra);

    // INTERNET_SCHEME_HTTPS == 2 in winhttp.h
    let is_https = comps.nScheme.0 == 2;
    let port = comps.nPort;

    // SAFETY: Standard WinHTTP synchronous session/connection/request sequence with RAII guards.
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
        let _ = WinHttpSetTimeouts(session.0, 3000, 3000, 3000, 5000);

        let host_w = to_wide_null(&host);
        let connect = WinHttpHandle(WinHttpConnect(session.0, PCWSTR(host_w.as_ptr()), port, 0));
        if connect.0.is_null() {
            return Err(format!("WinHttpConnect failed for `{host}:{port}`"));
        }

        let verb_w = to_wide_null(if method.trim().is_empty() {
            "GET"
        } else {
            method.trim()
        });
        let obj_w = to_wide_null(&object);
        let req_flags = if is_https {
            WINHTTP_FLAG_SECURE
        } else {
            WINHTTP_OPEN_REQUEST_FLAGS(0)
        };
        let request = WinHttpHandle(WinHttpOpenRequest(
            connect.0,
            PCWSTR(verb_w.as_ptr()),
            PCWSTR(obj_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            req_flags,
        ));
        if request.0.is_null() {
            return Err("WinHttpOpenRequest failed".into());
        }

        let header_block = if headers.is_empty() {
            None
        } else {
            let joined = headers
                .iter()
                .map(|(k, v)| format!("{k}: {v}\r\n"))
                .collect::<String>();
            Some(joined.encode_utf16().collect::<Vec<u16>>())
        };

        WinHttpSendRequest(
            request.0,
            header_block.as_deref(),
            None,
            0,
            0,
            0,
        )
        .map_err(|e| format!("WinHttpSendRequest failed: {e}"))?;

        WinHttpReceiveResponse(request.0, std::ptr::null_mut())
            .map_err(|e| format!("WinHttpReceiveResponse failed: {e}"))?;

        let mut status_code = 0u32;
        let mut status_size = std::mem::size_of::<u32>() as u32;
        let _ = WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&mut status_code as *mut u32).cast()),
            &mut status_size,
            std::ptr::null_mut(),
        );

        let mut hdr_bytes = 0u32;
        let _ = WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_RAW_HEADERS_CRLF,
            PCWSTR::null(),
            None,
            &mut hdr_bytes,
            std::ptr::null_mut(),
        );
        let resp_etag = if hdr_bytes > 0 {
            let mut buf = vec![0u16; (hdr_bytes as usize).div_ceil(2)];
            if WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_RAW_HEADERS_CRLF,
                PCWSTR::null(),
                Some(buf.as_mut_ptr().cast()),
                &mut hdr_bytes,
                std::ptr::null_mut(),
            )
            .is_ok()
            {
                let raw_hdr = String::from_utf16_lossy(&buf[..(hdr_bytes as usize) / 2]);
                raw_hdr.lines().find_map(|l| {
                    let (k, v) = l.split_once(':')?;
                    if k.trim().eq_ignore_ascii_case("etag") {
                        Some(v.trim().to_string())
                    } else {
                        None
                    }
                })
            } else {
                None
            }
        } else {
            None
        };

        let mut bytes = Vec::new();
        const MAX_BODY_BYTES: usize = 2 * 1024 * 1024;
        loop {
            let mut avail = 0u32;
            WinHttpQueryDataAvailable(request.0, &mut avail)
                .map_err(|e| format!("WinHttpQueryDataAvailable failed: {e}"))?;
            if avail == 0 {
                break;
            }
            let to_read = (avail as usize).min(MAX_BODY_BYTES.saturating_sub(bytes.len()));
            if to_read == 0 {
                break;
            }
            let mut chunk = vec![0u8; to_read];
            let mut read = 0u32;
            WinHttpReadData(
                request.0,
                chunk.as_mut_ptr().cast(),
                to_read as u32,
                &mut read,
            )
            .map_err(|e| format!("WinHttpReadData failed: {e}"))?;
            if read == 0 {
                break;
            }
            bytes.extend_from_slice(&chunk[..read as usize]);
        }

        let body = String::from_utf8_lossy(&bytes).into_owned();
        Ok((status_code, body, resp_etag))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    #[test]
    fn fetches_json_from_local_http_server() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
        let addr = listener.local_addr().unwrap();

        let server = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut req_buf = [0u8; 1024];
                let _ = stream.read(&mut req_buf);
                let body = r#"{"models":["qwen3:32b"],"ok":true}"#;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(resp.as_bytes());
            }
        });

        let url = format!("http://127.0.0.1:{}/api/ps", addr.port());
        let env = fetch_http_source("ollama", &url, "GET", &BTreeMap::new(), Some("json"));
        let _ = server.join();

        assert_eq!(env.status, SourceStatus::Ok, "error: {:?}", env.error);
        assert_eq!(env.data["ok"], true);
        assert_eq!(env.data["models"][0], "qwen3:32b");
    }

    #[test]
    fn reuses_cached_body_on_http_304_etag() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind etag port");
        let addr = listener.local_addr().unwrap();

        let server = std::thread::spawn(move || {
            for idx in 0..2 {
                if let Ok((mut stream, _)) = listener.accept() {
                    let mut buf = [0u8; 1024];
                    let n = stream.read(&mut buf).unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]);
                    if idx == 0 {
                        let body = r#"{"cached":true,"count":7}"#;
                        let resp = format!(
                            "HTTP/1.1 200 OK\r\nETag: \"v1\"\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                            body.len(),
                            body
                        );
                        let _ = stream.write_all(resp.as_bytes());
                    } else {
                        assert!(req.contains("If-None-Match: \"v1\""));
                        let resp = "HTTP/1.1 304 Not Modified\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                        let _ = stream.write_all(resp.as_bytes());
                    }
                }
            }
        });

        let url = format!("http://127.0.0.1:{}/etag", addr.port());
        let env1 = fetch_http_source("etag", &url, "GET", &BTreeMap::new(), Some("json"));
        let env2 = fetch_http_source("etag", &url, "GET", &BTreeMap::new(), Some("json"));
        let _ = server.join();

        assert_eq!(env1.status, SourceStatus::Ok);
        assert_eq!(env2.status, SourceStatus::Ok);
        assert_eq!(env2.data["count"], 7);
    }
}
