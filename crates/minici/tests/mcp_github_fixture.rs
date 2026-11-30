//! `minici mcp` must answer `minici_breakdown` and `minici_shrink` on the known-good GitHub Actions
//! fixture with a non-empty, well-formed JSON result and no `isError`.
//!
//! Spawns the real binary over stdio.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

// Strict RFC 8259 syntax check; the crate has no JSON parser and no serde_json dependency.
fn is_json(s: &str) -> bool {
    fn ws(b: &[u8], i: &mut usize) {
        while matches!(b.get(*i), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            *i += 1;
        }
    }
    fn lit(b: &[u8], i: &mut usize, word: &[u8]) -> bool {
        let ok = b[*i..].starts_with(word);
        *i += if ok { word.len() } else { 0 };
        ok
    }
    fn digits(b: &[u8], i: &mut usize) -> bool {
        let start = *i;
        while b.get(*i).is_some_and(u8::is_ascii_digit) {
            *i += 1;
        }
        *i > start
    }
    fn string(b: &[u8], i: &mut usize) -> bool {
        if b.get(*i) != Some(&b'"') {
            return false;
        }
        *i += 1;
        while let Some(&c) = b.get(*i) {
            *i += 1;
            match c {
                b'"' => return true,
                b'\\' => match b.get(*i) {
                    Some(b'u') => {
                        let hex = b.get(*i + 1..*i + 5).unwrap_or(&[]);
                        if hex.len() != 4 || !hex.iter().all(u8::is_ascii_hexdigit) {
                            return false;
                        }
                        *i += 5;
                    }
                    Some(b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't') => *i += 1,
                    _ => return false,
                },
                c if c < 0x20 => return false,
                _ => {}
            }
        }
        false
    }
    fn number(b: &[u8], i: &mut usize) -> bool {
        if b.get(*i) == Some(&b'-') {
            *i += 1;
        }
        if b.get(*i) == Some(&b'0') {
            *i += 1;
        } else if !digits(b, i) {
            return false;
        }
        if b.get(*i) == Some(&b'.') {
            *i += 1;
            if !digits(b, i) {
                return false;
            }
        }
        if matches!(b.get(*i), Some(b'e' | b'E')) {
            *i += 1;
            if matches!(b.get(*i), Some(b'+' | b'-')) {
                *i += 1;
            }
            if !digits(b, i) {
                return false;
            }
        }
        true
    }
    fn container(b: &[u8], i: &mut usize, close: u8, object: bool) -> bool {
        ws(b, i);
        if b.get(*i) == Some(&close) {
            *i += 1;
            return true;
        }
        loop {
            if object {
                ws(b, i);
                if !string(b, i) {
                    return false;
                }
                ws(b, i);
                if b.get(*i) != Some(&b':') {
                    return false;
                }
                *i += 1;
            }
            if !value(b, i) {
                return false;
            }
            ws(b, i);
            match b.get(*i) {
                Some(b',') => *i += 1,
                Some(&c) if c == close => {
                    *i += 1;
                    return true;
                }
                _ => return false,
            }
        }
    }
    fn value(b: &[u8], i: &mut usize) -> bool {
        ws(b, i);
        match b.get(*i) {
            Some(b'{') => {
                *i += 1;
                container(b, i, b'}', true)
            }
            Some(b'[') => {
                *i += 1;
                container(b, i, b']', false)
            }
            Some(b'"') => string(b, i),
            Some(b't') => lit(b, i, b"true"),
            Some(b'f') => lit(b, i, b"false"),
            Some(b'n') => lit(b, i, b"null"),
            Some(_) => number(b, i),
            None => false,
        }
    }
    let b = s.as_bytes();
    let mut i = 0;
    value(b, &mut i) && {
        ws(b, &mut i);
        i == b.len()
    }
}

// Returns the unescaped `result.content[0].text` of a `tools/call` response line.
fn tool_text(envelope: &str) -> String {
    let key = "\"text\":\"";
    let start = envelope.find(key).expect("response has no text field") + key.len();
    let mut out = String::new();
    let mut chars = envelope[start..].chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => break,
            '\\' => match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('b') => out.push('\u{8}'),
                Some('f') => out.push('\u{c}'),
                Some('u') => {
                    let hex: String = chars.by_ref().take(4).collect();
                    let code = u32::from_str_radix(&hex, 16).expect("bad \\u escape");
                    out.push(char::from_u32(code).expect("bad \\u code point"));
                }
                Some(other) => out.push(other),
                None => break,
            },
            _ => out.push(c),
        }
    }
    out
}

#[test]
fn is_json_accepts_valid_and_rejects_malformed() {
    assert!(is_json(r#"{"a": [1, -2.5e3, true, null, "x\n"], "b": {}}"#));
    for bad in [
        r#"{"a":1,}"#,
        "[1,]",
        r#"{"a" 1}"#,
        "{'a':1}",
        "01",
        "\"tab\there\"",
        "{} x",
    ] {
        assert!(!is_json(bad), "accepted malformed: {bad}");
    }
}

#[test]
fn mcp_breakdown_and_shrink_return_json_on_github_fixture() {
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/ci/github-actions");
    let mut child = Command::new(env!("CARGO_BIN_EXE_minici"))
        .args(["mcp", "--path"])
        .arg(&fixture)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn `minici mcp`");
    let tools = [(1, "minici_breakdown"), (2, "minici_shrink")];
    {
        // Dropping stdin at the end of this block gives the server EOF, so it exits.
        let mut stdin = child.stdin.take().unwrap();
        for (id, tool) in tools {
            let req = format!(
                r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/call","params":{{"name":"{tool}"}}}}"#
            );
            writeln!(stdin, "{req}").unwrap();
        }
    }
    let out = child.wait_with_output().expect("wait for `minici mcp`");
    let stdout = String::from_utf8(out.stdout).unwrap();
    let responses: Vec<&str> = stdout.lines().collect();
    assert_eq!(
        responses.len(),
        tools.len(),
        "one response per request:\n{stdout}"
    );

    for (resp, (id, tool)) in responses.iter().zip(tools) {
        assert!(
            resp.starts_with(&format!(r#"{{"jsonrpc":"2.0","id":{id},"result":"#)),
            "{tool}: not a JSON-RPC result for id {id}: {resp}"
        );
        assert!(
            is_json(resp),
            "{tool}: envelope is not well-formed JSON: {resp}"
        );
        assert!(
            resp.contains(r#""isError":false"#),
            "{tool}: missing isError:false: {resp}"
        );

        let text = tool_text(resp);
        assert!(!text.trim().is_empty(), "{tool}: empty result text");
        assert!(
            is_json(&text),
            "{tool}: result text is not well-formed JSON:\n{text}"
        );
        assert!(
            text.trim_start().starts_with('{'),
            "{tool}: result is not a JSON object"
        );
    }
}
