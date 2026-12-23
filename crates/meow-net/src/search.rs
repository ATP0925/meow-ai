use crate::http::fetch_url;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct SearchHit {
    pub title: String,
    pub url: String,
}

/// Fast HTML -> plain text stripper (no heavy DOM crate needed on 32-bit Android 9).
pub fn extract_plain_text(html: &str, max_chars: usize) -> String {
    let mut out = String::with_capacity(html.len().min(max_chars));
    let mut in_tag = false;
    let mut in_skip_block = false;
    let mut tag_buf = String::new();
    let mut last_space = true;

    for ch in html.chars() {
        if ch == '<' {
            in_tag = true;
            tag_buf.clear();
            continue;
        }
        if in_tag {
            if ch == '>' {
                in_tag = false;
                let tag = tag_buf.trim().to_ascii_lowercase();
                if tag.starts_with("script") || tag.starts_with("style") {
                    in_skip_block = true;
                } else if tag.starts_with("/script") || tag.starts_with("/style") {
                    in_skip_block = false;
                } else if !last_space {
                    out.push(' ');
                    last_space = true;
                }
            } else if tag_buf.len() < 32 {
                tag_buf.push(ch);
            }
            continue;
        }
        if in_skip_block {
            continue;
        }
        if ch.is_whitespace() {
            if !last_space {
                out.push(' ');
                last_space = true;
            }
        } else {
            out.push(ch);
            last_space = false;
        }
        if out.len() >= max_chars {
            break;
        }
    }

    decode_basic_entities(out.trim())
}

pub fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Runs a lightweight DuckDuckGo Lite HTML search.
pub fn web_search(query: &str, max_results: usize) -> Result<Vec<SearchHit>, String> {
    let url = format!("https://lite.duckduckgo.com/lite/?q={}", url_encode(query));
    let resp = fetch_url(&url, 12)?;
    if resp.status >= 400 {
        return Err(format!("Search returned HTTP {}.", resp.status));
    }
    Ok(parse_ddg_lite_hits(&resp.body, max_results))
}

fn parse_ddg_lite_hits(html: &str, max_results: usize) -> Vec<SearchHit> {
    let mut hits = Vec::new();
    let mut cursor = 0;
    let needle = "result-link";
    while hits.len() < max_results {
        let Some(pos) = html[cursor..].find(needle) else {
            break;
        };
        let abs = cursor + pos;
        cursor = abs + needle.len();
        let slice = &html[abs.saturating_sub(160)..html.len().min(abs + 400)];
        let href = slice
            .find("href=\"")
            .and_then(|i| {
                let s = &slice[i + 6..];
                s.find('"').map(|e| &s[..e])
            })
            .unwrap_or("");
        let title = slice
            .find('>')
            .and_then(|i| {
                let s = &slice[i + 1..];
                s.find("</a>").map(|e| extract_plain_text(&s[..e], 140))
            })
            .unwrap_or_default();
        if !href.is_empty() && !title.is_empty() {
            hits.push(SearchHit {
                title,
                url: decode_basic_entities(href),
            });
        }
    }
    hits
}

fn decode_basic_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_scripts_and_tags() {
        let html = "<html><style>.x{}</style><body><h1>Hello</h1><script>var a=1;</script><p>Meow &amp; Rust</p></body></html>";
        assert_eq!(extract_plain_text(html, 200), "Hello Meow & Rust");
    }

    #[test]
    fn encodes_query_strings() {
        assert_eq!(url_encode("rust android armv7!"), "rust+android+armv7%21");
    }
}
