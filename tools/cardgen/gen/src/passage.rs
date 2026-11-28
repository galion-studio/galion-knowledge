// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Galion Labs

//! Source passages written by the fetcher (C1) as `sources/<shard>.jsonl`.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::{Error, Result};

pub const MAX_PASSAGE_CHARS: usize = 6000;
pub const MAX_CANDIDATES: usize = 48;
const MIN_SPAN_CHARS: usize = 24;
const MAX_SPAN_CHARS: usize = 800;

#[derive(Debug, Clone)]
pub struct Slice {
    pub start: usize,
    pub end: usize,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct Passage {
    pub passage_id: String,
    pub text: String,
    pub sent_chars: usize,
    pub truncated: bool,
    pub sha256: String,
    pub title: String,
    pub url: String,
    pub author: String,
    pub date: String,
    pub accessed: String,
    pub licence: String,
    pub category: String,
    pub said_by: String,
    pub source_class: String,
    pub candidates: Vec<Slice>,
}

#[derive(Debug)]
pub struct ShardFile {
    pub shard: String,
    pub passages: Vec<Passage>,
}

pub fn load_sources(
    path: &Path,
    only_shard: Option<&str>,
    limit: Option<usize>,
) -> Result<Vec<ShardFile>> {
    let files = source_files(path)?;
    let mut out = Vec::new();
    let mut seen = 0usize;
    let mut matched_shard = false;
    for file in files {
        let shard = file
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        if !slug_ok(&shard) {
            return Err(Error::refused(format!(
                "{}: shard file name must match the card id pattern",
                file.display()
            )));
        }
        if let Some(only) = only_shard {
            if shard != only {
                continue;
            }
            matched_shard = true;
        }
        let mut passages = load_jsonl(&file)?;
        if let Some(limit) = limit {
            let room = limit.saturating_sub(seen);
            if room == 0 {
                break;
            }
            if passages.len() > room {
                passages.truncate(room);
            }
        }
        seen += passages.len();
        out.push(ShardFile { shard, passages });
        if limit.is_some_and(|limit| seen >= limit) {
            break;
        }
    }
    if out.is_empty() {
        if let Some(only) = only_shard {
            if !matched_shard {
                return Err(Error::refused(format!(
                    "shard {only} not found under {}",
                    path.display()
                )));
            }
        }
        return Err(Error::refused(format!(
            "no source passages under {}",
            path.display()
        )));
    }
    Ok(out)
}

fn source_files(path: &Path) -> Result<Vec<PathBuf>> {
    if path.is_file() {
        return Ok(vec![path.to_path_buf()]);
    }
    if !path.is_dir() {
        return Err(Error::refused(format!(
            "sources path not found: {}",
            path.display()
        )));
    }
    let mut files = Vec::new();
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let file = entry.path();
        if file.extension().and_then(|ext| ext.to_str()) == Some("jsonl") {
            files.push(file);
        }
    }
    files.sort();
    if files.is_empty() {
        return Err(Error::refused(format!(
            "no .jsonl files in {}",
            path.display()
        )));
    }
    Ok(files)
}

fn load_jsonl(path: &Path) -> Result<Vec<Passage>> {
    let raw = fs::read_to_string(path)?;
    let raw = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
    let mut passages = Vec::new();
    let mut seen_ids = std::collections::HashSet::new();
    for (number, line) in raw.lines().enumerate() {
        let line_no = number + 1;
        if line.trim().is_empty() {
            continue;
        }
        let value: Value = serde_json::from_str(line)
            .map_err(|err| Error::refused(format!("{}:{line_no}: {err}", path.display())))?;
        let object = value.as_object().ok_or_else(|| {
            Error::refused(format!(
                "{}:{line_no}: expected a JSON object",
                path.display()
            ))
        })?;
        let passage_id = first_str(object, &["passage_id", "id"]).ok_or_else(|| {
            Error::refused(format!("{}:{line_no}: missing passage_id", path.display()))
        })?;
        if passage_id.is_empty() || passage_id.contains(['\n', '\r']) {
            return Err(Error::refused(format!(
                "{}:{line_no}: passage_id must be a single line",
                path.display()
            )));
        }
        if !seen_ids.insert(passage_id.clone()) {
            return Err(Error::refused(format!(
                "{}:{line_no}: duplicate passage_id {passage_id}",
                path.display()
            )));
        }
        let full = first_str(object, &["text", "passage"]).unwrap_or_default();
        passages.push(prepare_passage(
            passage_id,
            &full,
            first_str(object, &["title"]).unwrap_or_else(|| "Untitled source".to_string()),
            first_str(object, &["url"]).unwrap_or_default(),
            first_str(object, &["author"]).unwrap_or_default(),
            first_str(object, &["date"]).unwrap_or_default(),
            first_str(object, &["accessed"]).unwrap_or_default(),
            first_str(object, &["licence", "license"]).unwrap_or_default(),
            first_str(object, &["category"]).unwrap_or_default(),
            first_str(object, &["said_by"]).unwrap_or_default(),
            first_str(object, &["source_class"]).unwrap_or_default(),
        ));
    }
    Ok(passages)
}

fn first_str(object: &serde_json::Map<String, Value>, keys: &[&str]) -> Option<String> {
    for key in keys {
        if let Some(value) = object.get(*key).and_then(Value::as_str) {
            return Some(value.trim().to_string());
        }
    }
    None
}

pub fn prepare_passage(
    passage_id: String,
    full: &str,
    title: String,
    url: String,
    author: String,
    date: String,
    accessed: String,
    licence: String,
    category: String,
    said_by: String,
    source_class: String,
) -> Passage {
    let sent_chars = full.chars().count().min(MAX_PASSAGE_CHARS);
    let truncated = full.chars().count() > MAX_PASSAGE_CHARS;
    let text = take_chars(full, MAX_PASSAGE_CHARS).to_string();
    let sha256 = format!("{:x}", Sha256::digest(text.as_bytes()));
    let candidates = candidate_spans(&text);
    Passage {
        passage_id,
        text,
        sent_chars,
        truncated,
        sha256,
        title,
        url,
        author,
        date,
        accessed,
        licence,
        category,
        said_by,
        source_class,
        candidates,
    }
}

fn take_chars(text: &str, max: usize) -> &str {
    if text.chars().count() <= max {
        return text;
    }
    for (count, (idx, _)) in text.char_indices().enumerate() {
        if count == max {
            return &text[..idx];
        }
    }
    text
}

pub fn candidate_spans(text: &str) -> Vec<Slice> {
    let mut spans = Vec::new();
    let mut from = 0usize;
    for line in text.split('\n') {
        if line.is_empty() {
            continue;
        }
        let Some(rel) = text[from..].find(line) else {
            continue;
        };
        let abs = from + rel;
        from = abs + line.len();
        add_piece(&mut spans, text, abs, line);
        if spans.len() >= MAX_CANDIDATES {
            break;
        }
    }
    spans.truncate(MAX_CANDIDATES);
    spans
}

fn add_piece(out: &mut Vec<Slice>, text: &str, abs: usize, piece: &str) {
    let Some((lead, end)) = trimmed_bounds(piece) else {
        return;
    };
    let body = &piece[lead..end];
    let count = body.chars().count();
    if (MIN_SPAN_CHARS..=MAX_SPAN_CHARS).contains(&count) {
        push_span(out, text, abs + lead, abs + end);
        return;
    }
    if count < MIN_SPAN_CHARS {
        return;
    }
    for (start, stop) in sentence_ranges(body) {
        let sentence = &body[start..stop];
        let Some((slead, send)) = trimmed_bounds(sentence) else {
            continue;
        };
        let sentence = &sentence[slead..send];
        let scount = sentence.chars().count();
        let origin = abs + lead + start + slead;
        if (MIN_SPAN_CHARS..=MAX_SPAN_CHARS).contains(&scount) {
            push_span(out, text, origin, origin + sentence.len());
        } else if scount > MAX_SPAN_CHARS {
            push_windows(out, text, origin, sentence);
        }
        if out.len() >= MAX_CANDIDATES {
            return;
        }
    }
}

fn push_windows(out: &mut Vec<Slice>, text: &str, origin: usize, sentence: &str) {
    let mut window_start = 0usize;
    let mut chars = 0usize;
    for (idx, ch) in sentence.char_indices() {
        chars += 1;
        let boundary = chars >= 400 && ch.is_whitespace();
        let last = idx + ch.len_utf8() == sentence.len();
        if boundary || last {
            let stop = if last { sentence.len() } else { idx };
            if let Some((lead, end)) = trimmed_bounds(&sentence[window_start..stop]) {
                let start = origin + window_start + lead;
                let end_abs = origin + window_start + end;
                let count = text[start..end_abs].chars().count();
                if (MIN_SPAN_CHARS..=MAX_SPAN_CHARS).contains(&count) {
                    push_span(out, text, start, end_abs);
                }
            }
            window_start = if last {
                sentence.len()
            } else {
                idx + ch.len_utf8()
            };
            chars = 0;
            if out.len() >= MAX_CANDIDATES {
                return;
            }
        }
    }
}

fn push_span(out: &mut Vec<Slice>, text: &str, start: usize, end: usize) {
    if start >= end || end > text.len() {
        return;
    }
    if !text.is_char_boundary(start) || !text.is_char_boundary(end) {
        return;
    }
    if out
        .iter()
        .any(|span| span.start == start && span.end == end)
    {
        return;
    }
    out.push(Slice {
        start,
        end,
        text: text[start..end].to_string(),
    });
}

fn trimmed_bounds(text: &str) -> Option<(usize, usize)> {
    let lead = text.len() - text.trim_start().len();
    let trail = text.len() - text.trim_end().len();
    let end = text.len() - trail;
    if lead >= end {
        None
    } else {
        Some((lead, end))
    }
}

/// Sentence ends at `.` `?` `!` when the previous byte is not a digit.
/// `17.5` stays one sentence.
fn sentence_ranges(piece: &str) -> Vec<(usize, usize)> {
    let bytes = piece.as_bytes();
    let mut ranges = Vec::new();
    let mut start = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        let byte = bytes[i];
        if matches!(byte, b'.' | b'?' | b'!') {
            let prev_digit = i > 0 && bytes[i - 1].is_ascii_digit();
            let next = bytes.get(i + 1).copied();
            let at_end = next.is_none_or(|next| next.is_ascii_whitespace());
            if !prev_digit && at_end {
                ranges.push((start, i + 1));
                start = i + 1;
                while start < bytes.len() && bytes[start].is_ascii_whitespace() {
                    start += 1;
                }
                i = start;
                continue;
            }
        }
        i += 1;
    }
    if start < bytes.len() {
        ranges.push((start, bytes.len()));
    }
    ranges
}

pub fn slug_ok(value: &str) -> bool {
    let mut parts = value.split(['.', '-']);
    let Some(first) = parts.next() else {
        return false;
    };
    if !part_ok(first) {
        return false;
    }
    parts.all(part_ok)
}

fn part_ok(part: &str) -> bool {
    !part.is_empty()
        && part
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
}

pub fn slug(raw: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            dash = false;
        } else if !out.is_empty() && !dash {
            out.push('-');
            dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.len() > 80 {
        out.truncate(80);
        while out.ends_with('-') {
            out.pop();
        }
    }
    if out.is_empty() {
        out.push('x');
    }
    out
}

/// Host rules copied from `v2/tools/truth-gate/truth-gate.toml`.
pub fn banned_host(url: &str) -> bool {
    let Some(host) = host_of(url) else {
        return false;
    };
    const SUFFIXES: &[&str] = &[
        "wikipedia.org",
        "wikipedia.com",
        "wikimedia.org",
        "wikidata.org",
        "wikimediafoundation.org",
        "wikiwand.com",
        "wikiless.org",
        "dbpedia.org",
        "everipedia.org",
        "thefullwiki.org",
        "wiki2.org",
    ];
    const SUBSTRINGS: &[&str] = &["wikipedia", "wikiwand", "wikiless", "dbpedia"];
    if SUFFIXES
        .iter()
        .any(|suffix| host == *suffix || host.ends_with(&format!(".{suffix}")))
    {
        return true;
    }
    SUBSTRINGS.iter().any(|needle| host.contains(needle))
}

pub fn usable_url(url: &str) -> bool {
    let url = url.trim();
    (url.starts_with("https://") || url.starts_with("http://"))
        && !url.chars().any(|ch| ch.is_whitespace())
        && !banned_host(url)
}

fn host_of(url: &str) -> Option<String> {
    let rest = url.trim().split_once("://")?.1;
    let hostport = rest.split(['/', '?', '#']).next()?;
    let host = hostport
        .rsplit_once('@')
        .map(|(_, host)| host)
        .unwrap_or(hostport);
    let host = host.split(':').next()?.trim();
    if host.is_empty() {
        None
    } else {
        Some(host.to_ascii_lowercase())
    }
}

pub fn local_miss_reason(passage: &Passage) -> Option<&'static str> {
    if passage.text.trim().is_empty() {
        return Some("empty_passage");
    }
    if banned_host(&passage.url) {
        return Some("banned_source");
    }
    if passage.candidates.is_empty() {
        return Some("no_quotable_span");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimal_stays_inside_one_sentence() {
        let text = "The sample bureau table for 2024 lists 42 stations. The same table says the mean reading was 17.5 units.";
        let spans = candidate_spans(text);
        assert_eq!(spans.len(), 2);
        assert!(spans[0].text.contains("42 stations"));
        assert!(spans[1].text.contains("17.5"));
        assert!(!spans[0].text.contains("17.5"));
        for span in &spans {
            assert_eq!(&text[span.start..span.end], span.text);
        }
    }

    #[test]
    fn short_lines_are_dropped_and_offsets_match() {
        let text = "Too short.\nThe sample bureau table for 2024 lists 42 stations in the row.\n";
        let spans = candidate_spans(text);
        assert_eq!(spans.len(), 1);
        assert_eq!(&text[spans[0].start..spans[0].end], spans[0].text);
        assert!(spans[0].text.starts_with("The sample"));
    }

    #[test]
    fn wikipedia_hosts_are_banned_and_wikisource_is_not() {
        assert!(banned_host("https://en.wikipedia.org/wiki/Example"));
        assert!(banned_host("https://en.m.wikipedia.org/wiki/Example"));
        assert!(banned_host("https://www.wikimedia.org/page"));
        assert!(banned_host("https://dbpedia.org/resource/Example"));
        assert!(!banned_host("https://en.wikisource.org/wiki/Example"));
        assert!(!banned_host("https://openstax.org/books/biology-2e"));
        assert!(!usable_url("https://en.wikipedia.org/wiki/Example"));
        assert!(usable_url("https://openstax.org/books/biology-2e"));
    }

    #[test]
    fn truncation_is_a_char_prefix() {
        let long = "é".repeat(MAX_PASSAGE_CHARS + 5);
        let passage = prepare_passage(
            "p".into(),
            &long,
            "t".into(),
            "".into(),
            "".into(),
            "".into(),
            "".into(),
            "".into(),
            "".into(),
            "".into(),
            "".into(),
        );
        assert!(passage.truncated);
        assert_eq!(passage.sent_chars, MAX_PASSAGE_CHARS);
        assert_eq!(passage.text.chars().count(), MAX_PASSAGE_CHARS);
        let again = format!("{:x}", Sha256::digest(passage.text.as_bytes()));
        assert_eq!(again, passage.sha256);
    }

    #[test]
    fn slug_matches_the_card_pattern() {
        assert_eq!(slug("Hello World!"), "hello-world");
        assert!(slug_ok(&slug("Hello World!")));
        assert!(slug_ok("000"));
        assert!(!slug_ok(""));
        assert!(!slug_ok("HasUpper"));
    }
}
