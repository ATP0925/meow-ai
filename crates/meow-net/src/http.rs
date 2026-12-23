use meow_core::validate_url;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::process::Command;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status: u16,
    pub body: String,
}

/// Fetches a URL using pure-Rust HTTP/1.1 for `http://` or argv-safe system `curl` for `https://`.
pub fn fetch_url(raw_url: &str, timeout_secs: u64) -> Result<HttpResponse, String> {
    let url = validate_url(raw_url)?;
    if url.starts_with("http://") {
        if let Ok(resp) = raw_http_request("GET", &url, None, &[], timeout_secs) {
            return Ok(resp);
        }
    }
    curl_request("GET", &url, None, &[], timeout_secs)
}

/// Sends a JSON POST request (pure-Rust HTTP/1.1 for LAN `http://`, argv-safe `curl` for `https://`).
pub fn post_json(
    raw_url: &str,
    json_body: &str,
    headers: &[(&str, &str)],
    timeout_secs: u64,
) -> Result<HttpResponse, String> {
    let url = validate_url(raw_url)?;
    if url.starts_with("http://") {
        if let Ok(resp) = raw_http_request("POST", &url, Some(json_body), headers, timeout_secs) {
            return Ok(resp);
        }
    }
    curl_request("POST", &url, Some(json_body), headers, timeout_secs)
}

fn find_curl_bin() -> &'static str {
    let termux = "/data/data/com.termux/files/usr/bin/curl";
    if std::path::Path::new(termux).exists() {
        return termux;
    }
    let android = "/system/bin/curl";
    if std::path::Path::new(android).exists() {
        return android;
    }
    #[cfg(windows)]
    {
        "curl.exe"
    }
    #[cfg(not(windows))]
    {
        "curl"
    }
}

fn curl_request(
    method: &str,
    url: &str,
    body: Option<&str>,
    headers: &[(&str, &str)],
    timeout_secs: u64,
) -> Result<HttpResponse, String> {
    let curl = find_curl_bin();
    let max_time = timeout_secs.max(1).to_string();
    let mut cmd = Command::new(curl);
    cmd.arg("-sS")
        .arg("-L")
        .arg("--max-time")
        .arg(&max_time)
        .arg("-X")
        .arg(method)
        .arg("-w")
        .arg("\n__MEOW_STATUS__:%{http_code}");

    for (k, v) in headers {
        cmd.arg("-H").arg(format!("{k}: {v}"));
    }
    if let Some(payload) = body {
        cmd.arg("-H").arg("Content-Type: application/json");
        cmd.arg("--data-binary").arg(payload);
    }
    cmd.arg(url);

    let out = cmd
        .output()
        .map_err(|e| format!("HTTPS transport '{curl}' unavailable: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "curl failed ({}): {}",
            out.status,
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }

    let raw = String::from_utf8_lossy(&out.stdout);
    let marker = "\n__MEOW_STATUS__:";
    if let Some(idx) = raw.rfind(marker) {
        let content = raw[..idx].to_string();
        let code = raw[idx + marker.len()..]
            .trim()
            .parse::<u16>()
            .unwrap_or(200);
        Ok(HttpResponse {
            status: code,
            body: content,
        })
    } else {
        Ok(HttpResponse {
            status: 200,
            body: raw.into_owned(),
        })
    }
}

fn raw_http_request(
    method: &str,
    url: &str,
    body: Option<&str>,
    headers: &[(&str, &str)],
    timeout_secs: u64,
) -> Result<HttpResponse, String> {
    let rest = url
        .strip_prefix("http://")
        .ok_or_else(|| "Only http:// supported in raw TCP client.".to_string())?;
    let (authority, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) if p.chars().all(|c| c.is_ascii_digit()) => (
            h,
            p.parse::<u16>().map_err(|_| "Invalid port.".to_string())?,
        ),
        _ => (authority, 80),
    };

    let addr = format!("{host}:{port}")
        .to_socket_addrs()
        .map_err(|e| format!("DNS error: {e}"))?
        .next()
        .ok_or_else(|| "No address resolved.".to_string())?;
    let timeout = Duration::from_secs(timeout_secs.max(1));
    let mut stream =
        TcpStream::connect_timeout(&addr, timeout).map_err(|e| format!("Connect failed: {e}"))?;
    stream.set_read_timeout(Some(timeout)).ok();
    stream.set_write_timeout(Some(timeout)).ok();

    let payload = body.unwrap_or("");
    let mut req = format!(
        "{method} {path} HTTP/1.1\r\nHost: {authority}\r\nConnection: close\r\nUser-Agent: MeowAI/0.1\r\n"
    );
    for (k, v) in headers {
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    if body.is_some() {
        req.push_str("Content-Type: application/json\r\n");
        req.push_str(&format!("Content-Length: {}\r\n", payload.len()));
    }
    req.push_str("\r\n");
    req.push_str(payload);

    stream
        .write_all(req.as_bytes())
        .map_err(|e| format!("Write failed: {e}"))?;

    let mut raw = Vec::new();
    stream
        .read_to_end(&mut raw)
        .map_err(|e| format!("Read failed: {e}"))?;
    let text = String::from_utf8_lossy(&raw);
    let (head, resp_body) = text
        .split_once("\r\n\r\n")
        .ok_or_else(|| "Malformed HTTP response.".to_string())?;
    let status = head
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(0);
    let is_chunked = head.lines().any(|l| {
        let lower = l.to_ascii_lowercase();
        lower.starts_with("transfer-encoding:") && lower.contains("chunked")
    });
    let decoded = if is_chunked {
        decode_chunked(resp_body)
    } else {
        resp_body.to_string()
    };

    Ok(HttpResponse {
        status,
        body: decoded,
    })
}

fn decode_chunked(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some((size_line, after_size)) = rest.split_once("\r\n") {
        let hex = size_line.split(';').next().unwrap_or("").trim();
        let Ok(size) = usize::from_str_radix(hex, 16) else {
            return input.to_string();
        };
        if size == 0 {
            break;
        }
        if after_size.len() < size {
            out.push_str(after_size);
            break;
        }
        out.push_str(&after_size[..size]);
        rest = after_size[size..]
            .strip_prefix("\r\n")
            .unwrap_or(&after_size[size..]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_chunked_http_body() {
        let raw = "5\r\nHello\r\n7\r\n, Meow!\r\n0\r\n\r\n";
        assert_eq!(decode_chunked(raw), "Hello, Meow!");
    }
}
