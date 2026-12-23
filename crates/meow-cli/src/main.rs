use meow_android::{execute_android_intent, has_root};
use meow_core::{route_input, TaskIntent, TaskResult};
use meow_net::{extract_plain_text, fetch_url, query_ai_brain, web_search};
use meow_voice::{listen_once, speak, voice_capabilities};
use std::time::Instant;

mod server;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let json_mode = args.iter().any(|a| a == "--json");
    let clean: Vec<&str> = args
        .iter()
        .filter(|a| a.as_str() != "--json")
        .map(String::as_str)
        .collect();

    if clean.is_empty() {
        print_usage();
        return;
    }

    match clean[0] {
        "doctor" => {
            let root = has_root();
            let vc = voice_capabilities();
            let local_llm = std::env::var("MEOW_LOCAL_LLM_URL")
                .ok()
                .filter(|s| !s.is_empty());
            let cloud_ready = std::env::var("MEOW_CLOUD_API_KEY")
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false);
            let data = serde_json::json!({
                "version": env!("CARGO_PKG_VERSION"),
                "arch": std::env::consts::ARCH,
                "os": std::env::consts::OS,
                "root": root,
                "stt": vc.stt_available,
                "tts": vc.tts_available,
                "local_llm_configured": local_llm.is_some(),
                "cloud_llm_configured": cloud_ready,
            });
            let msg = format!(
                "Meow AI v{} ({}/{}) | root={} | stt={} | tts={} | local_llm={} | cloud_llm={}",
                env!("CARGO_PKG_VERSION"),
                std::env::consts::OS,
                std::env::consts::ARCH,
                root,
                vc.stt_available,
                vc.tts_available,
                local_llm.is_some(),
                cloud_ready
            );
            emit(
                &TaskResult::done("doctor", msg, 0).with_data(data),
                json_mode,
            );
        }
        "status" => {
            let res = run_task("battery status");
            emit(&res, json_mode);
        }
        "run" => {
            let input = clean[1..].join(" ");
            let res = run_task(&input);
            emit(&res, json_mode);
        }
        "ask" => {
            let prompt = clean[1..].join(" ");
            let res = run_llm(&prompt);
            emit(&res, json_mode);
        }
        "fetch" => {
            if clean.len() < 2 {
                emit(
                    &TaskResult::needs_info("fetch", "Usage: meow fetch <url>", 0),
                    json_mode,
                );
                return;
            }
            let res = run_fetch(clean[1]);
            emit(&res, json_mode);
        }
        "voice" => match listen_once() {
            Ok(spoken) => {
                let res = run_task(&spoken);
                emit(&res, json_mode);
                let _ = speak(&res.spoken_line());
            }
            Err(e) => emit(&TaskResult::failed("voice", e, 0), json_mode),
        },
        "serve" => {
            let port: u16 = clean.get(1).and_then(|s| s.parse().ok()).unwrap_or(8787);
            if let Err(e) = server::serve_loopback(port) {
                eprintln!("Server error: {e}");
                std::process::exit(1);
            }
        }
        "--help" | "-h" | "help" => print_usage(),
        _ => {
            let input = clean.join(" ");
            let res = run_task(&input);
            emit(&res, json_mode);
        }
    }
}

pub fn run_task(input: &str) -> TaskResult {
    let intent = route_input(input);
    match intent {
        TaskIntent::WebFetch { url } => run_fetch(&url),
        TaskIntent::WebSearch { query } => run_search(&query),
        TaskIntent::LlmQuery { prompt } => run_llm(&prompt),
        other => execute_android_intent(&other),
    }
}

fn run_fetch(url: &str) -> TaskResult {
    let start = Instant::now();
    match fetch_url(url, 12) {
        Ok(resp) => {
            let text = extract_plain_text(&resp.body, 800);
            TaskResult::done(
                "web_fetch",
                format!("HTTP {} | {}", resp.status, text),
                start.elapsed().as_millis() as u64,
            )
            .with_data(serde_json::json!({ "status": resp.status, "url": url }))
        }
        Err(e) => TaskResult::failed("web_fetch", e, start.elapsed().as_millis() as u64),
    }
}

fn run_search(query: &str) -> TaskResult {
    let start = Instant::now();
    match web_search(query, 5) {
        Ok(hits) if hits.is_empty() => TaskResult::done(
            "web_search",
            format!("No results parsed for '{query}'."),
            start.elapsed().as_millis() as u64,
        ),
        Ok(hits) => {
            let summary = hits
                .iter()
                .enumerate()
                .map(|(i, h)| format!("{}. {} ({})", i + 1, h.title, h.url))
                .collect::<Vec<_>>()
                .join("\n");
            TaskResult::done("web_search", summary, start.elapsed().as_millis() as u64)
                .with_data(serde_json::json!({ "results": hits }))
        }
        Err(e) => TaskResult::failed("web_search", e, start.elapsed().as_millis() as u64),
    }
}

fn run_llm(prompt: &str) -> TaskResult {
    let start = Instant::now();
    match query_ai_brain(prompt) {
        Ok(ans) => TaskResult::done("llm_query", ans.text, start.elapsed().as_millis() as u64)
            .with_tier(ans.tier)
            .with_data(serde_json::json!({ "provider": ans.provider })),
        Err(e) => TaskResult::failed("llm_query", e, start.elapsed().as_millis() as u64),
    }
}

fn emit(result: &TaskResult, json_mode: bool) {
    if json_mode {
        println!(
            "{}",
            serde_json::to_string_pretty(result).unwrap_or_else(|_| "{}".into())
        );
    } else {
        println!(
            "[{:?} | {:?} | {}ms] {} -> {}",
            result.status, result.tier, result.duration_ms, result.action, result.message
        );
    }
}

fn print_usage() {
    println!(
        "Meow AI v{} — Fast Rust Android AI Engine",
        env!("CARGO_PKG_VERSION")
    );
    println!("Usage:");
    println!("  meow doctor [--json]");
    println!("  meow status [--json]");
    println!("  meow run \"<hinglish or english command>\" [--json]");
    println!("  meow ask \"<prompt>\" [--json]");
    println!("  meow fetch <url> [--json]");
    println!("  meow voice [--json]");
    println!("  meow serve [port]   (loopback 127.0.0.1 only; optional MEOW_TOKEN env)");
}
