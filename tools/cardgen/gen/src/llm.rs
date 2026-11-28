// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Galion Labs

//! HTTP/1.1 client for llama-server. It dials 127.0.0.1 only.
//! cardgen does not bind a port.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::draft::SYSTEM_PROMPT;

#[derive(Debug, Default, Clone)]
pub struct Timings {
    pub prompt_n: Option<u64>,
    pub predicted_n: Option<u64>,
    pub prompt_per_second: Option<f64>,
    pub predicted_per_second: Option<f64>,
}

#[derive(Debug)]
pub struct ChatReply {
    pub content: String,
    pub timings: Timings,
}

#[derive(Debug)]
pub enum ChatError {
    Http { status: u16, body: String },
    Transport(String),
}

impl ChatError {
    pub fn server_down(&self) -> bool {
        match self {
            ChatError::Transport(_) => true,
            ChatError::Http { status, .. } => *status == 429 || *status >= 500,
        }
    }

    pub fn bad_request(&self) -> bool {
        matches!(self, ChatError::Http { status: 400, .. })
    }
}

impl std::fmt::Display for ChatError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ChatError::Transport(message) => write!(f, "{message}"),
            ChatError::Http { status, body } => {
                let body: String = body.chars().take(400).collect();
                write!(f, "http {status} {body}")
            }
        }
    }
}

pub fn health_ok(port: u16) -> bool {
    match exchange("GET", "/health", None, port, Duration::from_secs(5)) {
        Ok((status, body)) => status == 200 && body.contains("\"ok\""),
        Err(_) => false,
    }
}

pub fn wait_healthy(port: u16, secs: u64) -> bool {
    let deadline = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < deadline {
        if health_ok(port) {
            return true;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    health_ok(port)
}

pub fn metrics(port: u16) -> Option<String> {
    match exchange("GET", "/metrics", None, port, Duration::from_secs(5)) {
        Ok((200, body)) => Some(body),
        _ => None,
    }
}

pub fn chat(
    port: u16,
    schema: &Value,
    user: &str,
    full_sampling: bool,
) -> std::result::Result<ChatReply, ChatError> {
    let body = request_body(user, schema, full_sampling);
    let text = serde_json::to_string(&body).map_err(|err| ChatError::Transport(err.to_string()))?;
    let (status, payload) = exchange(
        "POST",
        "/v1/chat/completions",
        Some(&text),
        port,
        Duration::from_secs(300),
    )?;
    if status != 200 {
        return Err(ChatError::Http {
            status,
            body: payload,
        });
    }
    parse_reply(&payload).map_err(ChatError::Transport)
}

fn request_body(user: &str, schema: &Value, full_sampling: bool) -> Value {
    let mut body = json!({
        "model": "cardgen",
        "temperature": 0,
        "seed": 1,
        "cache_prompt": true,
        "messages": [
            {"role": "system", "content": SYSTEM_PROMPT},
            {"role": "user", "content": user}
        ],
        "max_tokens": 256,
        "json_schema": schema,
        "response_format": {
            "type": "json_schema",
            "schema": schema,
            "json_schema": {
                "name": "card_draft",
                "strict": true,
                "schema": schema
            }
        }
    });
    if full_sampling {
        // repeat_penalty 1 keeps copied numbers intact. The default 1.1 does not.
        body["top_k"] = json!(1);
        body["repeat_penalty"] = json!(1.0);
        body["frequency_penalty"] = json!(0.0);
        body["presence_penalty"] = json!(0.0);
    }
    body
}

fn parse_reply(payload: &str) -> std::result::Result<ChatReply, String> {
    let value: Value = serde_json::from_str(payload).map_err(|err| err.to_string())?;
    let content = value["choices"][0]["message"]["content"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| "chat response has no message content".to_string())?;
    if content.trim().is_empty() {
        return Err("chat response content is empty".to_string());
    }
    let timings = &value["timings"];
    Ok(ChatReply {
        content,
        timings: Timings {
            prompt_n: timings["prompt_n"].as_u64(),
            predicted_n: timings["predicted_n"].as_u64(),
            prompt_per_second: timings["prompt_per_second"].as_f64(),
            predicted_per_second: timings["predicted_per_second"].as_f64(),
        },
    })
}

fn exchange(
    method: &str,
    path: &str,
    body: Option<&str>,
    port: u16,
    timeout: Duration,
) -> std::result::Result<(u16, String), ChatError> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(5))
        .map_err(|err| ChatError::Transport(err.to_string()))?;
    stream
        .set_read_timeout(Some(timeout))
        .map_err(|err| ChatError::Transport(err.to_string()))?;
    stream
        .set_write_timeout(Some(timeout))
        .map_err(|err| ChatError::Transport(err.to_string()))?;
    let mut head = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\nAccept: application/json\r\n"
    );
    if let Some(body) = body {
        head.push_str("Content-Type: application/json\r\n");
        head.push_str(&format!("Content-Length: {}\r\n", body.len()));
        head.push_str("\r\n");
        head.push_str(body);
    } else {
        head.push_str("\r\n");
    }
    stream
        .write_all(head.as_bytes())
        .map_err(|err| ChatError::Transport(err.to_string()))?;
    let bytes = read_response(&mut stream).map_err(ChatError::Transport)?;
    let (status, payload) = split_response(&bytes).map_err(ChatError::Transport)?;
    let text = String::from_utf8(payload).map_err(|err| ChatError::Transport(err.to_string()))?;
    Ok((status, text))
}

fn read_response(stream: &mut TcpStream) -> std::result::Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    let mut tmp = [0u8; 8192];
    loop {
        match stream.read(&mut tmp) {
            Ok(0) => break,
            Ok(n) => buf.extend_from_slice(&tmp[..n]),
            Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(err) if err.kind() == std::io::ErrorKind::WouldBlock && !buf.is_empty() => break,
            Err(err) => return Err(err.to_string()),
        }
        if buf.len() > 8 * 1024 * 1024 {
            return Err("response larger than 8 MiB".to_string());
        }
    }
    if buf.is_empty() {
        return Err("empty response".to_string());
    }
    Ok(buf)
}

fn split_response(bytes: &[u8]) -> std::result::Result<(u16, Vec<u8>), String> {
    let Some(split) = find_slice(bytes, b"\r\n\r\n") else {
        return Err("response has no header end".to_string());
    };
    let header = std::str::from_utf8(&bytes[..split]).map_err(|err| err.to_string())?;
    let mut lines = header.split("\r\n");
    let status_line = lines.next().unwrap_or("");
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .ok_or_else(|| format!("bad status line: {status_line}"))?
        .parse()
        .map_err(|_| format!("bad status line: {status_line}"))?;
    let mut content_length = None;
    let mut chunked = false;
    for line in lines {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        if name.eq_ignore_ascii_case("content-length") {
            content_length = value.trim().parse::<usize>().ok();
        }
        if name.eq_ignore_ascii_case("transfer-encoding")
            && value.to_ascii_lowercase().contains("chunked")
        {
            chunked = true;
        }
    }
    let mut body = bytes[split + 4..].to_vec();
    if chunked {
        body = decode_chunked(&body)?;
    } else if let Some(length) = content_length {
        if body.len() > length {
            body.truncate(length);
        }
    }
    Ok((status, body))
}

fn decode_chunked(data: &[u8]) -> std::result::Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut rest = data;
    loop {
        let Some(line_end) = find_slice(rest, b"\r\n") else {
            return Err("truncated chunk".to_string());
        };
        let line = std::str::from_utf8(&rest[..line_end]).map_err(|err| err.to_string())?;
        let size_hex = line.split(';').next().unwrap_or("").trim();
        let size = usize::from_str_radix(size_hex, 16).map_err(|err| err.to_string())?;
        rest = &rest[line_end + 2..];
        if size == 0 {
            break;
        }
        if rest.len() < size + 2 {
            return Err("short chunk".to_string());
        }
        out.extend_from_slice(&rest[..size]);
        rest = &rest[size + 2..];
    }
    Ok(out)
}

fn find_slice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_llama_server_timings() {
        let payload = r#"{
            "choices":[{"message":{"content":"{\"miss\":true}"}}],
            "timings":{"prompt_n":10,"prompt_per_second":100.5,"predicted_n":4,"predicted_per_second":40.25}
        }"#;
        let reply = parse_reply(payload).unwrap();
        assert!(reply.content.contains("miss"));
        assert_eq!(reply.timings.predicted_n, Some(4));
        assert_eq!(reply.timings.predicted_per_second, Some(40.25));
        assert_eq!(reply.timings.prompt_per_second, Some(100.5));
    }

    #[test]
    fn sampling_request_disables_repeat_penalty() {
        let schema = serde_json::json!({"type": "object"});
        let body = request_body("hello", &schema, true);
        assert_eq!(body["repeat_penalty"], 1.0);
        assert_eq!(body["temperature"], 0);
        assert_eq!(body["response_format"]["type"], "json_schema");
        assert_eq!(body["json_schema"]["type"], "object");
        assert_eq!(body["response_format"]["schema"]["type"], "object");
        let plain = request_body("hello", &schema, false);
        assert!(plain.get("repeat_penalty").is_none());
    }

    #[test]
    fn splits_content_length_and_chunked_bodies() {
        let raw = b"HTTP/1.1 200 OK\r\nContent-Length: 11\r\n\r\nhello worldEXTRA";
        let (status, body) = split_response(raw).unwrap();
        assert_eq!(status, 200);
        assert_eq!(body, b"hello world");
        let chunked = b"HTTP/1.1 503 Service Unavailable\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\n\r\n";
        let (status, body) = split_response(chunked).unwrap();
        assert_eq!(status, 503);
        assert_eq!(body, b"hello");
    }
}
