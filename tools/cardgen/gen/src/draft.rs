// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Galion Labs

//! Turn a grammar-constrained draft into a Knowledge V2 card.
//!
//! Provenance (url, author, date, evidence) is copied from the source line.
//! The model does not get to invent it. Evidence stays `weak` on a sourced
//! machine draft: one passage is not two independent sources.

use serde_json::{json, Value};

use crate::passage::{banned_host, usable_url, Passage, Slice};
use crate::MISS_ANSWER;

const WORLD_CATEGORIES: &[&str] = &[
    "science",
    "history",
    "philosophy",
    "nature",
    "medicine",
    "mathematics",
    "geography",
    "technology",
    "arts",
    "society",
    "law",
    "biology",
    "physics",
    "cosmology",
    "astronomy",
    "earth",
    "climate",
    "economics",
    "psychology",
    "politics",
    "religion",
    "method",
    "measurement",
    "chemistry",
    "development",
    "language",
    "everyday",
];

const MENTION: &[&str] = &["wikipedia", "wikimedia", "wikidata", "wikiwand", "dbpedia"];

pub const SYSTEM_PROMPT: &str = "\
Reply with one JSON object and nothing else. \
The only keys are miss and quote_indexes. \
quote_indexes are the bracket numbers of the sentences that support the claim. \
Use only those sentences. \
If none support a claim, set miss to true and quote_indexes to an empty array.";

#[derive(Debug)]
struct Draft {
    miss: bool,
    title: String,
    summary: String,
    claim_type: String,
    quote_indexes: Vec<i64>,
    contested_views: Vec<DraftView>,
}

#[derive(Debug)]
struct DraftView {
    label: String,
    summary: String,
    quote_index: i64,
}

#[derive(Debug)]
pub struct CardOut {
    pub id: String,
    pub json: String,
    pub passage_id: String,
}

#[derive(Debug)]
pub enum Outcome {
    Card(CardOut),
    Miss { passage_id: String, reason: String },
}

pub fn user_message(passage: &Passage) -> String {
    let mut out = String::new();
    field(&mut out, "source_title", &passage.title);
    field(&mut out, "author", &passage.author);
    field(&mut out, "date", &passage.date);
    field(&mut out, "category", &passage.category);
    out.push_str("sentences:\n");
    for (index, span) in passage.candidates.iter().enumerate() {
        let line = span.text.replace(['\n', '\r'], " ");
        out.push_str(&format!("[{index}] {line}\n"));
    }
    out
}

fn field(out: &mut String, key: &str, value: &str) {
    let flat = value.replace(['\n', '\r'], " ");
    out.push_str(key);
    out.push_str(": ");
    out.push_str(flat.trim());
    out.push('\n');
}

/// Grammar sent to llama-server. The model only picks indexes.
/// Title, summary, and the card JSON are built in Rust.
pub fn draft_schema(max_index: i64) -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["miss", "quote_indexes"],
        "properties": {
            "miss": {"type": "boolean"},
            "quote_indexes": {
                "type": "array",
                "maxItems": 4,
                "items": {
                    "type": "integer",
                    "minimum": 0,
                    "maximum": max_index
                }
            }
        }
    })
}

pub fn decide(_shard: &str, card_id: &str, passage: &Passage, draft_json: &str) -> Outcome {
    if banned_host(&passage.url) {
        return miss(passage, "banned_source");
    }
    let draft = match parse_draft(draft_json) {
        Some(draft) => draft,
        None => return miss(passage, "draft_json"),
    };
    if draft.miss {
        return miss(passage, "model_miss");
    }
    let chosen = indexes_to_spans(&passage.candidates, &draft.quote_indexes);
    if chosen.is_empty() {
        return miss(passage, "quote_not_in_passage");
    }

    let mut views = Vec::new();
    for view in &draft.contested_views {
        if mentioned(&view.label) || mentioned(&view.summary) {
            continue;
        }
        let Some(span) = span_at(&passage.candidates, view.quote_index) else {
            continue;
        };
        if mentioned(&span.text) {
            continue;
        }
        let label = squash(&view.label);
        if label.is_empty() {
            continue;
        }
        let summary = supported_text(&view.summary, &span.text, &span.text);
        views.push((label, summary, span));
    }
    let mut distinct = Vec::new();
    for view in views {
        if distinct
            .iter()
            .any(|(_, _, span): &(String, String, Slice)| span.start == view.2.start)
        {
            continue;
        }
        distinct.push(view);
    }
    let mut views = distinct;
    if views.len() < 2 {
        views.clear();
    }

    if chosen.iter().any(|span| mentioned(&span.text)) {
        return miss(passage, "banned_mention");
    }

    let claim = normalize_claim(&draft.claim_type, views.len());
    let noted: Vec<Slice> = if views.len() >= 2 {
        views.iter().map(|(_, _, span)| span.clone()).collect()
    } else {
        chosen.clone()
    };
    let support = noted
        .iter()
        .map(|span| span.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let claim_text = whole_sentences(&support);
    let title = clean_title(&draft.title, &support, &claim_text);
    let summary = supported_text(&draft.summary, &support, &claim_text);
    let note = provenance_note(passage, &noted);
    let sourced = usable_url(&passage.url);
    let (status, evidence, claim, sources) = if sourced {
        (
            "sourced - needs review",
            "weak",
            claim,
            vec![source_object(passage, &note)],
        )
    } else {
        let claim = if claim == "fact" {
            "interpretation".to_string()
        } else {
            claim
        };
        ("unsourced - needs review", "none", claim, Vec::new())
    };

    let contested = views
        .iter()
        .map(|(label, summary, _)| {
            json!({
                "label": label,
                "summary": summary,
                "status": status
            })
        })
        .collect::<Vec<_>>();

    let body = render_body(passage, &summary, &chosen, &views, status, &note);
    let category = if WORLD_CATEGORIES.contains(&passage.category.as_str()) {
        passage.category.clone()
    } else {
        "everyday".to_string()
    };
    let category_tag = category.clone();
    let said_by = if !passage.said_by.is_empty() {
        passage.said_by.clone()
    } else {
        passage.author.clone()
    };
    let card = json!({
        "id": card_id,
        "title": title,
        "section": "world",
        "category": category,
        "summary": summary,
        "body": body,
        "claim_type": claim,
        "sources": sources,
        "evidence_strength": evidence,
        "said_by": said_by,
        "as_of_date": as_of_date(&passage.date),
        "status": status,
        "contested_views": contested,
        "related": [],
        "tags": ["cardgen", "machine-draft", category_tag]
    });
    if let Err(reason) = card_ok(&card, passage, &noted) {
        return miss(passage, reason);
    }
    let json = serde_json::to_string_pretty(&card).unwrap_or_else(|_| "{}".to_string());
    Outcome::Card(CardOut {
        id: card_id.to_string(),
        json: format!("{json}\n"),
        passage_id: passage.passage_id.clone(),
    })
}

pub fn miss(passage: &Passage, reason: &str) -> Outcome {
    Outcome::Miss {
        passage_id: passage.passage_id.clone(),
        reason: reason.to_string(),
    }
}

pub fn miss_line(shard: &str, passage_id: &str, reason: &str) -> String {
    let line = json!({
        "shard": shard,
        "passage_id": passage_id,
        "answer": MISS_ANSWER,
        "reason": reason
    });
    format!("{line}\n")
}

fn indexes_to_spans(candidates: &[Slice], indexes: &[i64]) -> Vec<Slice> {
    let mut out = Vec::new();
    for index in indexes {
        let Some(span) = span_at(candidates, *index) else {
            continue;
        };
        if out.iter().any(|have: &Slice| have.start == span.start) {
            continue;
        }
        out.push(span);
        if out.len() == 4 {
            break;
        }
    }
    out
}

fn span_at(candidates: &[Slice], index: i64) -> Option<Slice> {
    if index < 0 {
        return None;
    }
    candidates.get(index as usize).cloned()
}

fn normalize_claim(raw: &str, views: usize) -> String {
    if views >= 2 {
        return "contested".to_string();
    }
    match raw {
        "fact" | "interpretation" | "opinion" => raw.to_string(),
        _ => "interpretation".to_string(),
    }
}

fn provenance_note(passage: &Passage, spans: &[Slice]) -> String {
    let mut note = String::new();
    note.push_str(&format!("passage_id={}\n", one_line(&passage.passage_id)));
    note.push_str(&format!("passage_sha256={}\n", passage.sha256));
    note.push_str(&format!("sent_chars={}\n", passage.sent_chars));
    note.push_str(&format!("truncated={}\n", passage.truncated));
    note.push_str("span_unit=utf8_bytes\n");
    for span in spans {
        note.push_str(&format!("span={}-{}\n", span.start, span.end));
    }
    note.push_str(&format!("licence={}\n", one_line(&passage.licence)));
    note.push_str(&format!(
        "source_class={}\n",
        one_line(&passage.source_class)
    ));
    if usable_url(&passage.url) {
        note.push_str("evidence=weak because this is a single-passage machine draft");
    } else {
        note.push_str("evidence=none because the source line has no usable url");
    }
    note
}

fn source_object(passage: &Passage, note: &str) -> Value {
    json!({
        "title": nonempty(&passage.title, "Untitled source"),
        "url": passage.url.trim(),
        "author": passage.author.trim(),
        "date": one_line(&passage.date),
        "accessed": accessed(&passage.accessed),
        "note": note
    })
}

fn render_body(
    passage: &Passage,
    summary: &str,
    spans: &[Slice],
    views: &[(String, String, Slice)],
    status: &str,
    note: &str,
) -> String {
    let who = if !passage.said_by.trim().is_empty() {
        passage.said_by.trim()
    } else if !passage.author.trim().is_empty() {
        passage.author.trim()
    } else {
        "author not on the source line"
    };
    let date = if passage.date.trim().is_empty() {
        "none".to_string()
    } else {
        one_line(&passage.date)
    };
    let accessed = if accessed(&passage.accessed).is_empty() {
        "none".to_string()
    } else {
        accessed(&passage.accessed)
    };
    let mut body = String::new();
    body.push_str(summary);
    body.push_str("\n\nSource record: ");
    body.push_str(who);
    body.push_str(", \"");
    body.push_str(&one_line(&passage.title));
    body.push_str("\", date ");
    body.push_str(&date);
    body.push_str(", accessed ");
    body.push_str(&accessed);
    body.push_str(". Status ");
    body.push_str(status);
    body.push_str(".\n");
    if views.len() >= 2 {
        body.push_str("\nThe passage states more than one side.\n");
        for (label, summary, span) in views {
            body.push_str("\n");
            body.push_str(label);
            body.push_str(": ");
            body.push_str(summary);
            body.push_str("\n\n");
            body.push_str(&blockquote(&span.text));
        }
    } else {
        for span in spans {
            body.push('\n');
            body.push_str(&blockquote(&span.text));
        }
    }
    body.push('\n');
    body.push_str(note);
    body.push('\n');
    body
}

fn blockquote(text: &str) -> String {
    let mut out = String::new();
    for line in text.lines() {
        out.push_str("> ");
        out.push_str(line);
        out.push('\n');
    }
    if out.is_empty() {
        out.push_str("> \n");
    }
    out
}

fn card_ok(
    card: &Value,
    passage: &Passage,
    spans: &[Slice],
) -> std::result::Result<(), &'static str> {
    let id = card["id"].as_str().unwrap_or("");
    if !crate::passage::slug_ok(id) {
        return Err("card_invariant");
    }
    for key in [
        "title",
        "summary",
        "body",
        "section",
        "category",
        "status",
        "claim_type",
        "evidence_strength",
    ] {
        if card[key].as_str().map(str::trim).unwrap_or("").is_empty() {
            return Err("card_invariant");
        }
    }
    if card["section"] != "world" {
        return Err("card_invariant");
    }
    let status = card["status"].as_str().unwrap_or("");
    let evidence = card["evidence_strength"].as_str().unwrap_or("");
    let claim = card["claim_type"].as_str().unwrap_or("");
    let sources = card["sources"].as_array();
    let empty_sources = sources.map(Vec::is_empty).unwrap_or(true);
    if status.contains("unsourced") {
        if !empty_sources || evidence != "none" || claim == "fact" {
            return Err("card_invariant");
        }
    } else if empty_sources || evidence != "weak" {
        return Err("card_invariant");
    }
    if claim == "fact" {
        let url = sources
            .and_then(|items| items.first())
            .and_then(|item| item["url"].as_str())
            .unwrap_or("");
        if !usable_url(url) {
            return Err("card_invariant");
        }
    }
    let body = card["body"].as_str().unwrap_or("");
    for span in spans {
        if &passage.text[span.start..span.end] != span.text {
            return Err("card_invariant");
        }
        if !body.contains(span.text.lines().next().unwrap_or("")) {
            return Err("card_invariant");
        }
    }
    if !as_of_ok(card["as_of_date"].as_str().unwrap_or("x")) {
        return Err("card_invariant");
    }
    Ok(())
}

fn supported_text(proposed: &str, support: &str, fallback: &str) -> String {
    let proposed = squash(proposed);
    if claim_fits(&proposed, support) {
        return proposed;
    }
    squash(fallback)
}

fn clean_title(proposed: &str, support: &str, fallback: &str) -> String {
    let proposed = squash(proposed);
    if claim_fits(&proposed, support) {
        return proposed;
    }
    let fallback = squash(fallback);
    if fallback.is_empty() {
        "Untitled draft".to_string()
    } else {
        fallback
    }
}

/// A model sentence is kept only when every number and every topic word
/// already occurs in the chosen sentences. Otherwise the claim is those
/// sentences, whole, with no mid-sentence cut.
fn claim_fits(proposed: &str, support: &str) -> bool {
    !proposed.is_empty()
        && !mentioned(proposed)
        && numbers_supported(proposed, support)
        && topic_words_supported(proposed, support)
}

fn whole_sentences(support: &str) -> String {
    let parts = sentence_texts(support);
    if parts.is_empty() {
        squash(support)
    } else {
        parts.join(" ")
    }
}

fn sentence_texts(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (start, stop) in crate::passage::sentence_bounds(text) {
        let sentence = text[start..stop].trim();
        if !sentence.is_empty() {
            out.push(squash(sentence));
        }
    }
    out
}

fn topic_words_supported(text: &str, support: &str) -> bool {
    let support = support.to_ascii_lowercase();
    topic_words(text)
        .into_iter()
        .all(|word| support.contains(&word))
}

fn topic_words(text: &str) -> Vec<String> {
    let mut word = String::new();
    let mut out = Vec::new();
    for ch in text.chars() {
        if ch.is_ascii_alphabetic() {
            word.push(ch.to_ascii_lowercase());
            continue;
        }
        push_topic(&mut out, &word);
        word.clear();
    }
    push_topic(&mut out, &word);
    out
}

fn push_topic(out: &mut Vec<String>, word: &str) {
    if word.len() >= 4 && !is_stopword(word) {
        out.push(word.to_string());
    }
}

fn is_stopword(word: &str) -> bool {
    matches!(
        word,
        "about"
            | "above"
            | "after"
            | "again"
            | "against"
            | "also"
            | "among"
            | "been"
            | "before"
            | "being"
            | "below"
            | "between"
            | "both"
            | "could"
            | "does"
            | "doing"
            | "down"
            | "during"
            | "each"
            | "else"
            | "from"
            | "have"
            | "having"
            | "here"
            | "into"
            | "just"
            | "more"
            | "most"
            | "only"
            | "onto"
            | "other"
            | "over"
            | "same"
            | "should"
            | "some"
            | "such"
            | "than"
            | "that"
            | "their"
            | "them"
            | "then"
            | "there"
            | "these"
            | "they"
            | "this"
            | "those"
            | "through"
            | "under"
            | "until"
            | "very"
            | "were"
            | "what"
            | "when"
            | "where"
            | "which"
            | "while"
            | "with"
            | "would"
            | "your"
    )
}

fn numbers_supported(text: &str, support: &str) -> bool {
    numbers(text)
        .into_iter()
        .all(|number| support.contains(&number))
}

fn numbers(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i].is_ascii_digit() {
            let start = i;
            while i < chars.len() && chars[i].is_ascii_digit() {
                i += 1;
            }
            if i < chars.len()
                && chars[i] == '.'
                && i + 1 < chars.len()
                && chars[i + 1].is_ascii_digit()
            {
                i += 1;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
            }
            let token: String = chars[start..i].iter().collect();
            let digits = token.chars().filter(|ch| ch.is_ascii_digit()).count();
            if digits >= 2 || token.contains('.') {
                out.push(token);
            }
            continue;
        }
        i += 1;
    }
    out
}

fn mentioned(text: &str) -> bool {
    let lowered = text.to_ascii_lowercase();
    MENTION.iter().any(|needle| lowered.contains(needle))
}

fn squash(text: &str) -> String {
    let mut out = String::new();
    let mut space = false;
    for ch in text.chars() {
        if ch.is_control() {
            continue;
        }
        if ch.is_whitespace() {
            if !out.is_empty() && !space {
                out.push(' ');
                space = true;
            }
        } else {
            out.push(ch);
            space = false;
        }
    }
    while out.ends_with(' ') {
        out.pop();
    }
    out
}

fn one_line(text: &str) -> String {
    squash(text)
}

fn nonempty(text: &str, fallback: &str) -> String {
    let text = text.trim();
    if text.is_empty() {
        fallback.to_string()
    } else {
        text.to_string()
    }
}

fn accessed(text: &str) -> String {
    let text = text.trim();
    if date_ymd(text) {
        text.to_string()
    } else {
        String::new()
    }
}

fn as_of_date(text: &str) -> String {
    let text = text.trim();
    if as_of_ok(text) {
        return text.to_string();
    }
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'-') {
                i += 1;
            }
            let token = &text[start..i];
            if as_of_ok(token) && token.chars().any(|ch| ch.is_ascii_digit()) {
                return token.to_string();
            }
            continue;
        }
        i += 1;
    }
    String::new()
}

fn as_of_ok(text: &str) -> bool {
    if text.is_empty() {
        return true;
    }
    let text = text.strip_prefix('-').unwrap_or(text);
    let mut parts = text.split('-');
    let Some(year) = parts.next() else {
        return false;
    };
    if year.is_empty() || year.len() > 6 || !year.bytes().all(|byte| byte.is_ascii_digit()) {
        return false;
    }
    let mut groups = 0;
    for part in parts {
        if groups == 2
            || !matches!(part.len(), 2)
            || !part.bytes().all(|byte| byte.is_ascii_digit())
        {
            return false;
        }
        groups += 1;
    }
    true
}

fn date_ymd(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| index == 4 || index == 7 || byte.is_ascii_digit())
}

fn parse_draft(text: &str) -> Option<Draft> {
    let text = strip_wrapped(text);
    let value: Value = serde_json::from_str(extract_json(text)).ok()?;
    let object = value.as_object()?;
    let quote_indexes = indexes_from(object.get("quote_indexes"));
    Some(Draft {
        miss: bool_from(object.get("miss")),
        title: string_from(object.get("title")),
        summary: string_from(object.get("summary")),
        claim_type: string_from(object.get("claim_type")),
        quote_indexes,
        contested_views: views_from(object.get("contested_views")),
    })
}

fn bool_from(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Bool(flag)) => *flag,
        Some(Value::String(text)) => text.eq_ignore_ascii_case("true"),
        _ => false,
    }
}

fn string_from(value: Option<&Value>) -> String {
    value
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string()
}

fn indexes_from(value: Option<&Value>) -> Vec<i64> {
    let Some(Value::Array(items)) = value else {
        return Vec::new();
    };
    items.iter().filter_map(index_from).collect()
}

fn index_from(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number
            .as_i64()
            .or_else(|| number.as_u64().map(|n| n as i64)),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}

fn views_from(value: Option<&Value>) -> Vec<DraftView> {
    let Some(Value::Array(items)) = value else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let object = item.as_object()?;
            let quote_index = index_from(object.get("quote_index")?)?;
            Some(DraftView {
                label: string_from(object.get("label")),
                summary: string_from(object.get("summary")),
                quote_index,
            })
        })
        .collect()
}

fn strip_wrapped(text: &str) -> &str {
    let mut text = text.trim();
    if let Some(rest) = text.find("</think>") {
        text = text[rest + "</think>".len()..].trim();
    }
    if let Some(start) = text.find("```") {
        let after = &text[start + 3..];
        let after = after
            .strip_prefix("json")
            .or_else(|| after.strip_prefix("JSON"))
            .unwrap_or(after)
            .trim_start();
        if let Some(end) = after.rfind("```") {
            return after[..end].trim();
        }
    }
    text
}

fn extract_json(text: &str) -> &str {
    let text = text.trim();
    let Some(start) = text.find('{') else {
        return text;
    };
    let Some(end) = text.rfind('}') else {
        return text;
    };
    if end > start {
        &text[start..=end]
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::passage::prepare_passage;

    fn sample() -> Passage {
        prepare_passage(
            "bureau-2024".into(),
            "The sample bureau table for 2024 lists 42 stations. The other note says the mean reading was 17.5 units and disputes a second count of 40.",
            "Sample bureau table".into(),
            "https://example.test/bureau".into(),
            "Sample Bureau".into(),
            "2024".into(),
            "2026-11-28".into(),
            "CC-BY-4.0".into(),
            "measurement".into(),
            "Sample Bureau".into(),
            "official".into(),
        )
    }

    #[test]
    fn indexed_quote_is_the_passage_span() {
        let passage = sample();
        let draft = r#"{"miss":false,"title":"42 stations","summary":"The table lists 42 stations.","claim_type":"fact","quote_indexes":[0],"contested_views":[]}"#;
        let outcome = decide("000", "gen.000.bureau-2024", &passage, draft);
        let Outcome::Card(card) = outcome else {
            panic!("expected a card");
        };
        assert!(card.json.contains("42 stations"));
        assert!(card.json.contains("\"evidence_strength\": \"weak\""));
        assert!(card.json.contains("\"status\": \"sourced - needs review\""));
        assert!(card.json.contains(&format!(
            "span={}-{}",
            passage.candidates[0].start, passage.candidates[0].end
        )));
        assert!(card.json.contains(&passage.sha256));
        let claim = title_and_summary(&card.json);
        assert!(!claim.contains("99"));
        let parsed: Value = serde_json::from_str(&card.json).unwrap();
        assert_eq!(parsed["section"], "world");
        assert_eq!(parsed["said_by"], "Sample Bureau");
        assert_eq!(parsed["as_of_date"], "2024");
    }

    #[test]
    fn invented_index_and_invented_number_do_not_land() {
        let passage = sample();
        let bad = r#"{"miss":false,"title":"99 moons","summary":"There are 99 moons.","claim_type":"fact","quote_indexes":[9],"contested_views":[]}"#;
        match decide("000", "gen.000.bureau-2024", &passage, bad) {
            Outcome::Miss { reason, .. } => assert_eq!(reason, "quote_not_in_passage"),
            Outcome::Card(_) => panic!("invented index must miss"),
        }
        let drifted = r#"{"miss":false,"title":"99 moons","summary":"There are 99 moons.","claim_type":"fact","quote_indexes":[0],"contested_views":[]}"#;
        let Outcome::Card(card) = decide("000", "gen.000.bureau-2024", &passage, drifted) else {
            panic!("a real index still makes a card");
        };
        let claim = title_and_summary(&card.json);
        assert!(!claim.contains("99"));
        assert!(claim.contains("42 stations"));
    }

    #[test]
    fn model_miss_is_the_exact_sentence() {
        let passage = sample();
        let draft = r#"{"miss":true,"title":"","summary":"","claim_type":"fact","quote_indexes":[],"contested_views":[]}"#;
        match decide("000", "gen.000.x", &passage, draft) {
            Outcome::Miss { passage_id, reason } => {
                assert_eq!(passage_id, "bureau-2024");
                assert_eq!(reason, "model_miss");
                let line = miss_line("000", &passage_id, &reason);
                let parsed: Value = serde_json::from_str(&line).unwrap();
                assert_eq!(parsed["answer"], MISS_ANSWER);
            }
            Outcome::Card(_) => panic!("miss"),
        }
    }

    #[test]
    fn missing_url_is_unsourced_and_not_a_fact() {
        let mut passage = sample();
        passage.url.clear();
        let draft = r#"{"miss":false,"title":"42 stations","summary":"The table lists 42 stations.","claim_type":"fact","quote_indexes":[0],"contested_views":[]}"#;
        let Outcome::Card(card) = decide("000", "gen.000.bureau-2024", &passage, draft) else {
            panic!("expected unsourced card");
        };
        assert!(card.json.contains("unsourced - needs review"));
        assert!(card.json.contains("\"sources\": []"));
        assert!(card.json.contains("\"evidence_strength\": \"none\""));
        assert!(card.json.contains("\"claim_type\": \"interpretation\""));
        assert!(card.json.contains(&passage.sha256));
        assert!(card.json.contains("span="));
    }

    #[test]
    fn two_sides_stay_side_by_side() {
        let passage = sample();
        let draft = r#"{"miss":false,"title":"Counts","summary":"The passage gives two counts.","claim_type":"fact","quote_indexes":[0],"contested_views":[{"label":"Table","summary":"42 stations","quote_index":0},{"label":"Other note","summary":"a second count of 40","quote_index":1}]}"#;
        let Outcome::Card(card) = decide("000", "gen.000.bureau-2024", &passage, draft) else {
            panic!("expected contested card");
        };
        assert!(card.json.contains("\"claim_type\": \"contested\""));
        assert!(card.json.contains("Table"));
        assert!(card.json.contains("Other note"));
        assert!(card.json.contains("The passage states more than one side."));
    }

    #[test]
    fn the_same_span_twice_is_not_a_dispute() {
        let passage = sample();
        let draft = r#"{"miss":false,"title":"42 stations","summary":"The table lists 42 stations.","claim_type":"contested","quote_indexes":[0],"contested_views":[{"label":"A","summary":"42 stations","quote_index":0},{"label":"B","summary":"42 stations","quote_index":0}]}"#;
        let Outcome::Card(card) = decide("000", "gen.000.bureau-2024", &passage, draft) else {
            panic!("expected a card");
        };
        assert!(card.json.contains("\"claim_type\": \"interpretation\""));
        assert!(card.json.contains("\"contested_views\": []"));
    }

    #[test]
    fn fallback_claim_is_the_whole_sentence_and_drops_foreign_topics() {
        let sentence = format!(
            "The sample bureau table for 2024 lists 42 stations and then continues {}until the row is finished.",
            "with the same published count ".repeat(16)
        );
        assert!(sentence.chars().count() > 400);
        let passage = prepare_passage(
            "bureau-long".into(),
            &sentence,
            "Sample bureau table".into(),
            "https://example.test/bureau".into(),
            "Sample Bureau".into(),
            "2024".into(),
            "2026-11-28".into(),
            "CC-BY-4.0".into(),
            "measurement".into(),
            "Sample Bureau".into(),
            "official".into(),
        );
        let draft = r#"{"miss":false,"title":"carbon properties","summary":"The carbon properties are 42.","claim_type":"fact","quote_indexes":[0],"contested_views":[]}"#;
        let Outcome::Card(card) = decide("000", "gen.000.bureau-long", &passage, draft) else {
            panic!("expected a card");
        };
        let parsed: Value = serde_json::from_str(&card.json).unwrap();
        assert_eq!(parsed["summary"].as_str(), Some(sentence.as_str()));
        assert_eq!(parsed["title"].as_str(), Some(sentence.as_str()));
        assert!(!card.json.contains('…'));
        assert!(!card.json.contains("carbon"));
    }

    #[test]
    fn schema_asks_only_for_indexes() {
        let schema = draft_schema(3);
        assert_eq!(schema["additionalProperties"], false);
        assert_eq!(schema["required"][0], "miss");
        assert_eq!(schema["required"][1], "quote_indexes");
        assert_eq!(schema["properties"]["quote_indexes"]["items"]["maximum"], 3);
        assert!(schema["properties"].get("title").is_none());
        assert!(schema["properties"].get("contested_views").is_none());
    }

    #[test]
    fn fenced_json_with_extra_keys_still_selects_the_sentence() {
        let passage = sample();
        let draft = "```json\n{\"miss\":false,\"quote_indexes\":[0],\"note\":\"ignore\"}\n```";
        let Outcome::Card(card) = decide("000", "gen.000.bureau-2024", &passage, draft) else {
            panic!("expected a card");
        };
        assert!(title_and_summary(&card.json).contains("42 stations"));
    }

    fn title_and_summary(card_json: &str) -> String {
        let parsed: Value = serde_json::from_str(card_json).unwrap();
        format!(
            "{}\n{}",
            parsed["title"].as_str().unwrap_or(""),
            parsed["summary"].as_str().unwrap_or("")
        )
    }
}
