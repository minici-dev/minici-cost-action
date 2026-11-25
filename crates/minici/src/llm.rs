//! Opt-in LLM rephrasing for `minici ask` (OpenAI-compatible `/v1/chat/completions`).
//!
//! The deterministic engine answer is computed first and is always the fallback. The model sees
//! only the question and the engine's answer JSON, and may rephrase the headline. Every `$` figure
//! in its reply must appear in that JSON, otherwise the template answer is kept and the reason is
//! recorded in `answer_source`. HTTP goes through `curl` (as the Jev routing path does). The API key
//! is passed on curl's stdin config, so it never appears in argv, in output, or in error text.

use crate::engine::json_escape;
use crate::jev::ClassifierAskResponse;
use std::env;
use std::io::Write;
use std::process::{Command, Stdio};

pub const LLM_TIMEOUT_SECS: u64 = 20;

const SYSTEM_PROMPT: &str = "You explain a CI/CD FinOps answer to a developer. You receive the user's question and a JSON object holding the computed answer. Reply in 2-4 plain sentences that answer the question using the JSON's headline_answer and bullet_receipts. Every dollar amount you write must be copied exactly from the JSON. Do not invent, estimate, or compute any number. Plain text only, no code fences.";

/// Connection settings for an OpenAI-compatible endpoint. Deliberately has no `Debug` derive so the key cannot be logged by accident.
#[derive(Clone)]
pub struct LlmConfig {
    pub base_url: String,
    pub model: String,
    pub api_key: Option<String>,
}

impl LlmConfig {
    /// Flags win over env. Returns `None` (keep the offline template answer) unless a URL is set.
    pub fn resolve(url_flag: Option<&str>, model_flag: Option<&str>) -> Option<Self> {
        let base_url = url_flag
            .map(str::to_string)
            .or_else(|| env::var("MINICI_LLM_URL").ok())?
            .trim()
            .to_string();
        if base_url.is_empty() {
            return None;
        }
        let model = model_flag
            .map(str::to_string)
            .or_else(|| env::var("MINICI_LLM_MODEL").ok())
            .unwrap_or_default()
            .trim()
            .to_string();
        let api_key = env::var("MINICI_LLM_KEY")
            .ok()
            .map(|k| k.trim().to_string())
            .filter(|k| !k.is_empty());
        Some(Self { base_url, model, api_key })
    }

    pub fn from_env() -> Option<Self> {
        Self::resolve(None, None)
    }
}

/// Rephrases `ans.headline_answer` with the configured model. On any failure the template answer is kept and `answer_source` says why.
pub fn rephrase_answer(ans: &mut ClassifierAskResponse, cfg: &LlmConfig) {
    rephrase_answer_with_timeout(ans, cfg, LLM_TIMEOUT_SECS);
}

fn rephrase_answer_with_timeout(ans: &mut ClassifierAskResponse, cfg: &LlmConfig, timeout_secs: u64) {
    let engine_json = ans.to_json();
    let outcome = request_reply(cfg, &ans.question, &engine_json, timeout_secs)
        .and_then(|reply| check_grounded(&reply, &engine_json).map(|()| reply));
    match outcome {
        Ok(reply) => {
            ans.headline_answer = reply;
            ans.answer_source = format!("llm:{}", cfg.model);
        }
        Err(reason) => {
            ans.answer_source = format!("template (LLM fallback: {})", redact(&reason, cfg));
        }
    }
}

fn request_reply(cfg: &LlmConfig, question: &str, engine_json: &str, timeout_secs: u64) -> Result<String, String> {
    if !(cfg.base_url.starts_with("http://") || cfg.base_url.starts_with("https://")) {
        return Err("LLM URL must start with http:// or https://".to_string());
    }
    if cfg.model.is_empty() {
        return Err("no model set (--llm-model or MINICI_LLM_MODEL)".to_string());
    }
    let user = format!("Question: {}\n\nComputed answer JSON:\n{}", question, engine_json);
    let body = format!(
        "{{\"model\":\"{}\",\"temperature\":0,\"messages\":[{{\"role\":\"system\",\"content\":\"{}\"}},{{\"role\":\"user\",\"content\":\"{}\"}}]}}",
        json_escape(&cfg.model),
        json_escape(SYSTEM_PROMPT),
        json_escape(&user)
    );
    let endpoint = format!("{}/chat/completions", cfg.base_url.trim_end_matches('/'));
    let mut conf = format!(
        "url = \"{}\"\nsilent\nshow-error\nfail\nmax-time = \"{}\"\nheader = \"Content-Type: application/json\"\n",
        curl_quote(&endpoint),
        timeout_secs
    );
    if let Some(key) = &cfg.api_key {
        conf.push_str(&format!("header = \"Authorization: Bearer {}\"\n", curl_quote(key)));
    }
    conf.push_str(&format!("data-binary = \"{}\"\n", curl_quote(&body)));

    let mut child = Command::new("curl")
        .args(["-K", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| "curl is not installed or not on PATH".to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(conf.as_bytes())
            .map_err(|_| "could not send request to curl".to_string())?;
    }
    let out = child
        .wait_with_output()
        .map_err(|_| "curl did not finish".to_string())?;
    match out.status.code() {
        Some(0) => {}
        Some(28) => return Err(format!("timed out after {}s", timeout_secs)),
        Some(code) => return Err(format!("HTTP request failed (curl exit {})", code)),
        None => return Err("HTTP request was interrupted".to_string()),
    }

    let raw = String::from_utf8_lossy(&out.stdout);
    let content = json_string_value(&raw, "content")
        .ok_or_else(|| "no assistant content in LLM response".to_string())?;
    let reply = content.trim().to_string();
    if reply.is_empty() {
        return Err("empty LLM reply".to_string());
    }
    Ok(reply)
}

/// Every `$` figure in `reply` must match some number in `engine_json` (to the cent).
fn check_grounded(reply: &str, engine_json: &str) -> Result<(), String> {
    let known = numbers_in(engine_json);
    for (text, value) in dollar_figures(reply) {
        if !known.iter().any(|n| (n - value).abs() < 0.005) {
            return Err(format!("ungrounded figure ${} not in engine answer JSON", text));
        }
    }
    Ok(())
}

/// `$`-prefixed figures as (text, value). A figure that cannot be parsed or is suffixed with letters (`$1.6k`) gets NaN, so it never grounds.
fn dollar_figures(text: &str) -> Vec<(String, f64)> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(idx) = rest.find('$') {
        let after = rest[idx + 1..].trim_start();
        let after = after.strip_prefix('-').unwrap_or(after);
        let raw: String = after
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',')
            .collect();
        let cleaned = raw.replace(',', "");
        let cleaned = cleaned.trim_end_matches('.');
        if cleaned.chars().any(|c| c.is_ascii_digit()) {
            let suffixed = after[raw.len()..].starts_with(|c: char| c.is_ascii_alphabetic());
            let value = match cleaned.parse::<f64>() {
                Ok(v) if !suffixed => v,
                _ => f64::NAN,
            };
            out.push((cleaned.to_string(), value));
        }
        rest = &rest[idx + 1..];
    }
    out
}

/// Every maximal numeric token in `text`, as an absolute value.
fn numbers_in(text: &str) -> Vec<f64> {
    let mut out = Vec::new();
    let mut chars = text.char_indices().peekable();
    while let Some((start, c)) = chars.next() {
        if !c.is_ascii_digit() {
            continue;
        }
        let mut end = start + c.len_utf8();
        while let Some(&(i, n)) = chars.peek() {
            if n.is_ascii_digit() || n == '.' || n == ',' {
                end = i + n.len_utf8();
                chars.next();
            } else {
                break;
            }
        }
        let token = text[start..end].replace(',', "");
        if let Ok(v) = token.trim_end_matches('.').parse::<f64>() {
            out.push(v);
        }
    }
    out
}

/// First string value for `key` in a JSON document. Tolerates whitespace around the colon and decodes escapes, including surrogate pairs.
fn json_string_value(raw: &str, key: &str) -> Option<String> {
    let needle = format!("\"{}\"", key);
    let rest = &raw[raw.find(&needle)? + needle.len()..];
    let rest = rest.trim_start().strip_prefix(':')?.trim_start();
    let mut chars = rest.strip_prefix('"')?.chars();
    let mut out = String::new();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                'b' => out.push('\u{8}'),
                'f' => out.push('\u{c}'),
                'u' => {
                    let code = hex4(&mut chars)?;
                    let ch = if (0xD800..0xDC00).contains(&code) {
                        if chars.next()? != '\\' || chars.next()? != 'u' {
                            return None;
                        }
                        let low = hex4(&mut chars)?;
                        char::from_u32(0x10000 + ((code - 0xD800) << 10) + (low.wrapping_sub(0xDC00) & 0x3FF))
                    } else {
                        char::from_u32(code)
                    };
                    out.push(ch.unwrap_or('\u{fffd}'));
                }
                other => out.push(other),
            },
            c => out.push(c),
        }
    }
    None
}

fn hex4(chars: &mut std::str::Chars) -> Option<u32> {
    let hex: String = chars.by_ref().take(4).collect();
    u32::from_str_radix(&hex, 16).ok()
}

/// Escapes a value for a double-quoted curl config string. Control characters become spaces (JSON bodies never contain raw ones).
fn curl_quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

fn redact(reason: &str, cfg: &LlmConfig) -> String {
    match cfg.api_key.as_deref() {
        Some(key) if !key.is_empty() => reason.replace(key, "***"),
        _ => reason.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write as _};
    use std::net::{TcpListener, TcpStream};
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    const KEY: &str = "sk-test-KEY-4242";
    const OK_BODY: &str = r#"{"id":"x","choices":[{"index":0,"message":{"role":"assistant","content":"Moving to ARM64 would save $1,600.00 per month."}}]}"#;
    const INVENTED_BODY: &str = r#"{"id":"x","choices":[{"index":0,"message":{"role":"assistant","content":"Moving to ARM64 would save $987654.00 per month."}}]}"#;

    /// One-shot mock of an OpenAI-compatible server. It sends the raw request to the channel, waits `delay`, then replies with `body`.
    fn mock_llm(body: &'static str, delay: Duration) -> (String, mpsc::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let _ = tx.send(read_request(&mut stream));
            thread::sleep(delay);
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = stream.write_all(resp.as_bytes());
        });
        (format!("http://{}/v1", addr), rx)
    }

    fn read_request(stream: &mut TcpStream) -> String {
        let mut buf = Vec::new();
        let mut chunk = [0u8; 1024];
        loop {
            let n = stream.read(&mut chunk).unwrap_or(0);
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&chunk[..n]);
            if let Some(head_end) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                let head = String::from_utf8_lossy(&buf[..head_end]).to_ascii_lowercase();
                let clen = head
                    .lines()
                    .find_map(|l| l.strip_prefix("content-length:").and_then(|v| v.trim().parse::<usize>().ok()))
                    .unwrap_or(0);
                if buf.len() >= head_end + 4 + clen {
                    break;
                }
            }
        }
        String::from_utf8_lossy(&buf).to_string()
    }

    fn sample_answer() -> ClassifierAskResponse {
        ClassifierAskResponse {
            question: "How much do we save migrating to ARM64?".to_string(),
            routed_intent: "runner_migration_roi".to_string(),
            confidence_score: 0.9,
            routing_source: "deterministic_router".to_string(),
            latency_ms: 1.0,
            headline_answer: "Migrating eligible jobs saves `$1600.00/mo`.".to_string(),
            bullet_receipts: vec!["Before -> After Monthly Compute: `$2400.00/mo` -> `$800.00/mo`".to_string()],
            recommended_command: "minici migrate --path . --to github-arm64 --apply".to_string(),
            answer_source: "template".to_string(),
        }
    }

    fn cfg(base_url: String) -> LlmConfig {
        LlmConfig {
            base_url,
            model: "qwen2.5:7b".to_string(),
            api_key: Some(KEY.to_string()),
        }
    }

    #[test]
    fn llm_success_uses_grounded_reply_and_sends_key_only_in_header() {
        let (base, rx) = mock_llm(OK_BODY, Duration::ZERO);
        let mut ans = sample_answer();
        rephrase_answer_with_timeout(&mut ans, &cfg(base), 5);
        assert_eq!(ans.answer_source, "llm:qwen2.5:7b");
        assert_eq!(ans.headline_answer, "Moving to ARM64 would save $1,600.00 per month.");
        let request = rx.recv().unwrap();
        assert!(request.starts_with("POST /v1/chat/completions"));
        assert!(request.contains(&format!("Authorization: Bearer {}", KEY)));
        assert!(request.contains("Computed answer JSON"));
        assert!(!ans.headline_answer.contains(KEY));
        assert!(!ans.answer_source.contains(KEY));
    }

    #[test]
    fn llm_timeout_falls_back_to_template() {
        let (base, _rx) = mock_llm(OK_BODY, Duration::from_secs(4));
        let mut ans = sample_answer();
        let before = ans.headline_answer.clone();
        rephrase_answer_with_timeout(&mut ans, &cfg(base), 1);
        assert_eq!(ans.headline_answer, before);
        assert_eq!(ans.answer_source, "template (LLM fallback: timed out after 1s)");
    }

    #[test]
    fn llm_invented_number_falls_back_to_template() {
        let (base, _rx) = mock_llm(INVENTED_BODY, Duration::ZERO);
        let mut ans = sample_answer();
        let before = ans.headline_answer.clone();
        rephrase_answer_with_timeout(&mut ans, &cfg(base), 5);
        assert_eq!(ans.headline_answer, before);
        assert_eq!(
            ans.answer_source,
            "template (LLM fallback: ungrounded figure $987654.00 not in engine answer JSON)"
        );
    }

    #[test]
    fn dollar_figures_are_matched_to_engine_json_numbers() {
        let json = sample_answer().to_json();
        assert!(check_grounded("Saves $1,600 and $800.00 a month.", &json).is_ok());
        assert!(check_grounded("Saves $1601 a month.", &json).is_err());
        assert!(check_grounded("Saves $1.6k a month.", &json).is_err());
        assert!(check_grounded("No dollar amounts here, 1601 jobs.", &json).is_ok());
        assert_eq!(dollar_figures("cost $1,234.5/mo and $-3.2")[0].1, 1234.5);
    }

    #[test]
    fn json_string_value_decodes_escapes_and_whitespace() {
        let raw = r#"{"choices":[{"message":{"content" : "café \"ok\"\n😀"}}]}"#;
        assert_eq!(json_string_value(raw, "content").unwrap(), "café \"ok\"\n\u{1F600}");
        assert!(json_string_value(r#"{"content":null}"#, "content").is_none());
    }

    #[test]
    fn resolve_needs_a_url_and_keeps_flags_ahead_of_env() {
        assert!(LlmConfig::resolve(Some(""), None).is_none());
        let cfg = LlmConfig::resolve(Some("http://localhost:11434/v1"), Some("qwen2.5:7b")).unwrap();
        assert_eq!(cfg.base_url, "http://localhost:11434/v1");
        assert_eq!(cfg.model, "qwen2.5:7b");
    }
}
