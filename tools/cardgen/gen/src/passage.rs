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
    /// Set when C1 already marked the topic miss or error. The generator
    /// records `I don't know.` and does not call the model.
    pub skip_reason: Option<String>,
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
        for passage in passages_from_object(object, line_no, path)? {
            if passage.passage_id.is_empty() || passage.passage_id.contains(['\n', '\r']) {
                return Err(Error::refused(format!(
                    "{}:{line_no}: passage_id must be a single line",
                    path.display()
                )));
            }
            if !seen_ids.insert(passage.passage_id.clone()) {
                return Err(Error::refused(format!(
                    "{}:{line_no}: duplicate passage_id {}",
                    path.display(),
                    passage.passage_id
                )));
            }
            passages.push(passage);
        }
    }
    Ok(passages)
}

/// A flat passage line, or one C1 topic line (`galion-cardgen-source/1`)
/// with `status` `ok` / `miss` / `error` and a nested `passages` array.
/// Licence stays on each passage. Miss and error topics are not sent to the model.
fn passages_from_object(
    object: &serde_json::Map<String, Value>,
    line_no: usize,
    path: &Path,
) -> Result<Vec<Passage>> {
    let schema = first_str(object, &["schema"]);
    if let Some(schema) = schema.as_deref() {
        if schema != "galion-cardgen-source/1" {
            return Err(Error::refused(format!(
                "{}:{line_no}: unknown schema {schema}",
                path.display()
            )));
        }
    }
    let nested = object.get("passages").and_then(Value::as_array).is_some()
        || schema.as_deref() == Some("galion-cardgen-source/1");
    if !nested {
        let passage_id = first_str(object, &["passage_id", "id"]).ok_or_else(|| {
            Error::refused(format!("{}:{line_no}: missing passage_id", path.display()))
        })?;
        return Ok(vec![passage_from_fields(object, &passage_id, None)]);
    }

    let status = first_str(object, &["status"]).unwrap_or_else(|| "ok".to_string());
    let topic_id = first_str(object, &["topic_id", "id", "passage_id"])
        .unwrap_or_else(|| format!("line-{line_no}"));
    match status.as_str() {
        "miss" => Ok(vec![skipped_passage(topic_id, "source_miss")]),
        "error" => Ok(vec![skipped_passage(topic_id, "source_error")]),
        "ok" => {
            let items = object
                .get("passages")
                .and_then(Value::as_array)
                .ok_or_else(|| {
                    Error::refused(format!(
                        "{}:{line_no}: status ok needs a passages array",
                        path.display()
                    ))
                })?;
            let mut out = Vec::new();
            for (index, item) in items.iter().enumerate() {
                let child = item.as_object().ok_or_else(|| {
                    Error::refused(format!(
                        "{}:{line_no}: passages[{index}] is not an object",
                        path.display()
                    ))
                })?;
                let passage_id = first_str(child, &["passage_id", "id"])
                    .unwrap_or_else(|| format!("{topic_id}-{index}"));
                out.push(passage_from_fields(child, &passage_id, Some(object)));
            }
            Ok(out)
        }
        other => Err(Error::refused(format!(
            "{}:{line_no}: status {other} is not ok, miss, or error",
            path.display()
        ))),
    }
}

fn passage_from_fields(
    object: &serde_json::Map<String, Value>,
    passage_id: &str,
    topic: Option<&serde_json::Map<String, Value>>,
) -> Passage {
    let inherit = |keys: &[&str]| -> String {
        first_str(object, keys)
            .or_else(|| topic.and_then(|topic| first_str(topic, keys)))
            .unwrap_or_default()
    };
    let title = inherit(&["title"]);
    prepare_passage(
        passage_id.to_string(),
        &inherit(&["text", "passage"]),
        if title.is_empty() {
            "Untitled source".to_string()
        } else {
            title
        },
        inherit(&["url"]),
        inherit(&["author"]),
        inherit(&["date"]),
        inherit(&["accessed"]),
        inherit(&["licence", "license"]),
        inherit(&["category"]),
        inherit(&["said_by"]),
        inherit(&["source_class"]),
    )
}

fn skipped_passage(passage_id: String, reason: &str) -> Passage {
    let mut passage = prepare_passage(
        passage_id,
        "",
        "Untitled source".into(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
    );
    passage.skip_reason = Some(reason.to_string());
    passage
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
        skip_reason: None,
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
    if line_skipped(piece) {
        return;
    }
    let Some((lead, end)) = trimmed_bounds(piece) else {
        return;
    };
    let body = &piece[lead..end];
    for (start, stop) in sentence_ranges(body) {
        let sentence = &body[start..stop];
        let Some((slead, send)) = trimmed_bounds(sentence) else {
            continue;
        };
        let sentence = &sentence[slead..send];
        if sentence.chars().count() < MIN_SPAN_CHARS || sentence_skipped(sentence) {
            continue;
        }
        let origin = abs + lead + start + slead;
        push_span(out, text, origin, origin + sentence.len());
        if out.len() >= MAX_CANDIDATES {
            return;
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

/// A sentence ends at `.` `?` `!` followed by a break.
/// Decimals (`17.5`), abbreviations (`Dr.`, `Fig.`), and initials (`A.`, `e.g.`) do not end it.
/// A sentence that ends on a number (`was 17.5.`) still ends.
pub fn sentence_bounds(text: &str) -> Vec<(usize, usize)> {
    sentence_ranges(text)
}

fn sentence_ranges(piece: &str) -> Vec<(usize, usize)> {
    let bytes = piece.as_bytes();
    let mut ranges = Vec::new();
    let mut start = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        if is_sentence_boundary(bytes, i) {
            ranges.push((start, i + 1));
            start = i + 1;
            while start < bytes.len() && bytes[start].is_ascii_whitespace() {
                start += 1;
            }
            i = start;
            continue;
        }
        i += 1;
    }
    if start < bytes.len() {
        ranges.push((start, bytes.len()));
    }
    ranges
}

fn is_sentence_boundary(bytes: &[u8], index: usize) -> bool {
    let punct = bytes[index];
    if !matches!(punct, b'.' | b'?' | b'!') {
        return false;
    }
    if punct == b'.' {
        if bytes
            .get(index + 1)
            .copied()
            .is_some_and(|byte| byte.is_ascii_digit())
        {
            return false;
        }
        let word = word_before(bytes, index);
        if word.len() == 1 && word.as_bytes()[0].is_ascii_alphabetic() {
            return false;
        }
        if is_abbreviation(word) {
            return false;
        }
    }
    let mut cursor = index + 1;
    while cursor < bytes.len() && matches!(bytes[cursor], b'"' | b'\'' | b')' | b']') {
        cursor += 1;
    }
    cursor >= bytes.len() || bytes[cursor].is_ascii_whitespace()
}

fn word_before(bytes: &[u8], dot: usize) -> &str {
    let mut start = dot;
    while start > 0 && bytes[start - 1].is_ascii_alphabetic() {
        start -= 1;
    }
    std::str::from_utf8(&bytes[start..dot]).unwrap_or("")
}

fn is_abbreviation(word: &str) -> bool {
    matches!(
        word.to_ascii_lowercase().as_str(),
        "al" | "approx"
            | "ca"
            | "capt"
            | "cf"
            | "ch"
            | "co"
            | "col"
            | "corp"
            | "dept"
            | "dr"
            | "ed"
            | "eds"
            | "eg"
            | "eq"
            | "eqs"
            | "esq"
            | "etc"
            | "fig"
            | "figs"
            | "gen"
            | "gov"
            | "hon"
            | "ie"
            | "inc"
            | "jr"
            | "lt"
            | "ltd"
            | "mr"
            | "mrs"
            | "ms"
            | "mt"
            | "no"
            | "nos"
            | "ph"
            | "pp"
            | "prof"
            | "ref"
            | "refs"
            | "rep"
            | "rev"
            | "sec"
            | "sen"
            | "sr"
            | "st"
            | "univ"
            | "vol"
            | "vols"
            | "vs"
    )
}

fn line_skipped(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed.is_empty()
        || is_caption_lead(trimmed)
        || is_list_fragment(trimmed)
        || is_panel_pair(trimmed)
}

fn sentence_skipped(sentence: &str) -> bool {
    is_caption_lead(sentence) || is_list_fragment(sentence) || is_panel_label(sentence)
}

fn is_panel_pair(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("is correct") && lower.contains("is incorrect")
}

fn is_panel_label(text: &str) -> bool {
    let lower = text.trim().trim_end_matches('.').to_ascii_lowercase();
    let words: Vec<&str> = lower.split_whitespace().collect();
    words.len() <= 8
        && words.contains(&"hypothesis")
        && (words.contains(&"correct") || words.contains(&"incorrect"))
}

fn is_caption_lead(text: &str) -> bool {
    let lower = text.trim_start().to_ascii_lowercase();
    for word in ["fig", "figure", "caption", "plate", "scheme", "diagram"] {
        if caption_word(&lower, word) {
            return true;
        }
    }
    let Some(rest) = lower.strip_prefix("table") else {
        return false;
    };
    let rest = rest.trim_start();
    rest.starts_with(|ch: char| ch.is_ascii_digit())
}

fn caption_word(lower: &str, word: &str) -> bool {
    let Some(rest) = lower.strip_prefix(word) else {
        return false;
    };
    let rest = rest.trim_start();
    rest.starts_with('.')
        || rest.starts_with(':')
        || rest.starts_with(|ch: char| ch.is_ascii_digit())
}

fn is_list_fragment(text: &str) -> bool {
    let trimmed = text.trim_start();
    let mut chars = trimmed.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if matches!(first, '•' | '·' | '–' | '—' | '∙') {
        return true;
    }
    let bytes = trimmed.as_bytes();
    if matches!(bytes[0], b'-' | b'*' | b'+')
        && bytes.get(1).is_some_and(|byte| byte.is_ascii_whitespace())
    {
        return true;
    }
    if trimmed.starts_with('(') {
        if let Some(end) = trimmed.find(')') {
            let inner = &trimmed[1..end];
            let rest = &trimmed[end + 1..];
            if is_enumerator(inner)
                && (rest.is_empty() || rest.starts_with(|ch: char| ch.is_whitespace()))
            {
                return true;
            }
        }
    }
    let token_end = trimmed
        .find(|ch: char| !ch.is_ascii_alphanumeric())
        .unwrap_or(trimmed.len());
    if token_end == 0 || token_end > 4 {
        return false;
    }
    let token = &trimmed[..token_end];
    if !is_enumerator(token) {
        return false;
    }
    let rest = &trimmed[token_end..];
    if token.len() == 1 && token.as_bytes()[0].is_ascii_uppercase() && rest.starts_with('.') {
        return false;
    }
    if rest.starts_with(')') {
        let after = &rest[1..];
        return after.is_empty() || after.starts_with(|ch: char| ch.is_whitespace());
    }
    if let Some(after_dot) = rest.strip_prefix('.') {
        if after_dot.starts_with(|ch: char| ch.is_ascii_digit()) {
            return false;
        }
        return after_dot.is_empty() || after_dot.starts_with(|ch: char| ch.is_whitespace());
    }
    false
}

fn is_enumerator(token: &str) -> bool {
    if token.is_empty() || token.len() > 4 {
        return false;
    }
    if token.bytes().all(|byte| byte.is_ascii_digit()) {
        return true;
    }
    if token.len() == 1 && token.as_bytes()[0].is_ascii_alphabetic() {
        return true;
    }
    token
        .bytes()
        .all(|byte| matches!(byte.to_ascii_lowercase(), b'i' | b'v' | b'x'))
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

pub fn local_miss_reason(passage: &Passage) -> Option<&str> {
    if let Some(reason) = passage.skip_reason.as_deref() {
        return Some(reason);
    }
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
    use std::path::Path;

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
    fn abbreviations_initials_and_decimals_stay_in_the_sentence() {
        let text = "Dr. A. Smith recorded 17.5 units in the sample bureau table. The next row lists 42 stations for 2024.";
        let spans = candidate_spans(text);
        assert_eq!(spans.len(), 2);
        assert!(spans[0].text.contains("Dr. A. Smith"));
        assert!(spans[0].text.contains("17.5"));
        assert!(spans[1].text.starts_with("The next row"));
        assert!(!spans[0].text.contains("42 stations"));
    }

    #[test]
    fn captions_and_list_fragments_are_not_candidates() {
        let text = "Figure 1. The hypothesis is correct. The hypothesis is incorrect.\n(a) The hypothesis is correct for this panel today.\nThe sample bureau table for 2024 lists 42 stations in the row.";
        let spans = candidate_spans(text);
        assert_eq!(spans.len(), 1);
        assert!(spans[0].text.contains("42 stations"));
        assert!(!spans[0].text.to_ascii_lowercase().contains("hypothesis"));
    }

    #[test]
    fn topic_line_keeps_the_passage_licence() {
        let raw = r#"{"schema":"galion-cardgen-source/1","status":"ok","topic_id":"cell","category":"biology","passages":[{"passage_id":"p1","text":"The sample bureau table for 2024 lists 42 stations in the published row.","title":"Biology 2e","url":"https://openstax.org/books/biology-2e","author":"OpenStax","date":"2020","licence":"CC-BY-4.0"}]}"#;
        let value: Value = serde_json::from_str(raw).unwrap();
        let passages = passages_from_object(
            value.as_object().unwrap(),
            1,
            Path::new("sources/000.jsonl"),
        )
        .unwrap();
        assert_eq!(passages.len(), 1);
        assert_eq!(passages[0].passage_id, "p1");
        assert_eq!(passages[0].licence, "CC-BY-4.0");
        assert_eq!(passages[0].category, "biology");
        assert!(passages[0].skip_reason.is_none());
        assert!(local_miss_reason(&passages[0]).is_none());
    }

    #[test]
    fn topic_miss_is_not_sent_to_the_model() {
        let raw = r#"{"schema":"galion-cardgen-source/1","status":"miss","topic_id":"cell"}"#;
        let value: Value = serde_json::from_str(raw).unwrap();
        let passages = passages_from_object(
            value.as_object().unwrap(),
            2,
            Path::new("sources/000.jsonl"),
        )
        .unwrap();
        assert_eq!(passages[0].passage_id, "cell");
        assert_eq!(local_miss_reason(&passages[0]), Some("source_miss"));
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
