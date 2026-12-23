use crate::run_task;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

/// Minimal loopback-only HTTP/1.1 JSON server (`127.0.0.1:<port>`).
/// Set `MEOW_TOKEN` env var to require `Authorization: Bearer <token>`.
pub fn serve_loopback(port: u16) -> Result<(), String> {
    let bind_addr = format!("127.0.0.1:{port}");
    let listener =
        TcpListener::bind(&bind_addr).map_err(|e| format!("Failed binding {bind_addr}: {e}"))?;
    let required_token = std::env::var("MEOW_TOKEN")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    println!(
        "Meow AI server listening on http://{bind_addr} (auth={})",
        required_token.is_some()
    );

    for stream in listener.incoming() {
        match stream {
            Ok(conn) => {
                let token_ref = required_token.as_deref();
                let _ = handle_client(conn, token_ref);
            }
            Err(e) => eprintln!("Accept error: {e}"),
        }
    }
    Ok(())
}

fn handle_client(mut stream: TcpStream, required_token: Option<&str>) -> Result<(), String> {
    stream.set_read_timeout(Some(Duration::from_secs(5))).ok();
    stream.set_write_timeout(Some(Duration::from_secs(5))).ok();

    let mut data = Vec::with_capacity(4096);
    let mut chunk = [0u8; 4096];
    let header_end;
    loop {
        let n = stream.read(&mut chunk).map_err(|e| e.to_string())?;
        if n == 0 {
            return Ok(());
        }
        data.extend_from_slice(&chunk[..n]);
        if let Some(pos) = data.windows(4).position(|w| w == b"\r\n\r\n") {
            header_end = pos + 4;
            break;
        }
        if data.len() > 16 * 1024 {
            return write_json(&mut stream, 400, r#"{"error":"headers too large"}"#);
        }
    }

    let head = String::from_utf8_lossy(&data[..header_end - 4]).into_owned();
    let content_length = head
        .lines()
        .find_map(|l| {
            let lower = l.to_ascii_lowercase();
            lower
                .strip_prefix("content-length:")
                .and_then(|v| v.trim().parse::<usize>().ok())
        })
        .unwrap_or(0)
        .min(64 * 1024);
    while data.len() - header_end < content_length {
        let n = stream.read(&mut chunk).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        data.extend_from_slice(&chunk[..n]);
        if data.len() > header_end + 64 * 1024 {
            break;
        }
    }
    let body_end = (header_end + content_length).min(data.len());
    let body = String::from_utf8_lossy(&data[header_end..body_end]);

    let mut lines = head.lines();
    let req_line = lines.next().unwrap_or("");
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("");

    if let Some(expected) = required_token {
        let auth_ok = head.lines().any(|l| {
            let lower = l.to_ascii_lowercase();
            if lower.starts_with("authorization:") {
                let raw_val = l["authorization:".len()..].trim();
                raw_val.len() >= 7
                    && raw_val[..7].eq_ignore_ascii_case("bearer ")
                    && ct_eq(raw_val[7..].trim(), expected)
            } else {
                false
            }
        });
        if !auth_ok {
            return write_json(&mut stream, 401, r#"{"error":"unauthorized"}"#);
        }
    }

    match (method, path) {
        ("GET", "/health") => write_json(
            &mut stream,
            200,
            &serde_json::json!({
                "ok": true,
                "service": "meow-ai",
                "version": env!("CARGO_PKG_VERSION"),
            })
            .to_string(),
        ),
        ("GET", "/status") => {
            let res = run_task("battery status");
            write_json(
                &mut stream,
                200,
                &serde_json::to_string(&res).unwrap_or_default(),
            )
        }
        ("POST", "/task") => {
            let Ok(v) = serde_json::from_str::<serde_json::Value>(&body) else {
                return write_json(&mut stream, 400, r#"{"error":"invalid json"}"#);
            };
            let Some(input) = v.get("input").and_then(|x| x.as_str()) else {
                return write_json(&mut stream, 400, r#"{"error":"missing 'input' string"}"#);
            };
            let res = run_task(input);
            write_json(
                &mut stream,
                200,
                &serde_json::to_string(&res).unwrap_or_default(),
            )
        }
        _ => write_json(&mut stream, 404, r#"{"error":"not found"}"#),
    }
}

fn write_json(stream: &mut TcpStream, code: u16, json: &str) -> Result<(), String> {
    let reason = match code {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        _ => "Error",
    };
    let resp = format!(
        "HTTP/1.1 {code} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{json}",
        json.len()
    );
    stream.write_all(resp.as_bytes()).map_err(|e| e.to_string())
}

fn ct_eq(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.bytes().zip(b.bytes()) {
        diff |= x ^ y;
    }
    diff == 0
}
