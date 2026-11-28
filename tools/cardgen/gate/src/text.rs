// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Galion Labs

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;
use sha2::{Digest, Sha256};

static IP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(?:(?:25[0-5]|2[0-4]\d|[01]?\d\d?)\.){3}(?:25[0-5]|2[0-4]\d|[01]?\d\d?)\b")
        .expect("ip pattern")
});

static DATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^-?[0-9]{1,6}(-[0-9]{2}){0,2}$").expect("date pattern")
});

static ACCESSED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[0-9]{4}-[0-9]{2}-[0-9]{2}$").expect("accessed pattern")
});

static ID: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[a-z0-9]+([.-][a-z0-9]+)*$").expect("id pattern")
});

const STOP: &[&str] = &[
    "a", "an", "the", "of", "to", "in", "on", "for", "and", "or", "is", "are", "was", "were", "be",
    "by", "with", "that", "this", "as", "at", "from", "it", "its",
];

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

pub fn contains_ip(text: &str) -> bool {
    IP.is_match(text)
}

pub fn redact_ips(text: &str) -> String {
    IP.replace_all(text, "[ip]").into_owned()
}

pub fn date_ok(text: &str) -> bool {
    DATE.is_match(text.trim())
}

pub fn accessed_ok(text: &str) -> bool {
    ACCESSED.is_match(text.trim())
}

pub fn id_ok(text: &str) -> bool {
    ID.is_match(text)
}

pub fn newline_norm(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

pub fn source_text_from_bytes(bytes: &[u8]) -> std::result::Result<(String, String), &'static str> {
    let hash = sha256_hex(bytes);
    let text = std::str::from_utf8(bytes).map_err(|_| "source_unreadable")?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    Ok((hash, newline_norm(text)))
}

/// Byte offsets are into the newline-normalised UTF-8 text.
pub fn span_in_source(
    text: &str,
    span: &str,
    byte_start: Option<usize>,
    byte_end: Option<usize>,
) -> std::result::Result<(), &'static str> {
    let span = newline_norm(span);
    if span.is_empty() {
        return Err("span_missing");
    }
    match (byte_start, byte_end) {
        (None, None) => {
            if text.contains(&span) {
                Ok(())
            } else {
                Err("span_not_verbatim")
            }
        }
        (Some(start), Some(end)) => {
            if end < start || end > text.len() || !text.is_char_boundary(start) || !text.is_char_boundary(end)
            {
                return Err("span_index_mismatch");
            }
            if &text[start..end] == span.as_str() {
                Ok(())
            } else {
                Err("span_index_mismatch")
            }
        }
        _ => Err("span_index_mismatch"),
    }
}

pub fn whitespace_norm(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn contains_whitespace_norm(haystack: &str, needle: &str) -> bool {
    let needle = whitespace_norm(needle);
    if needle.is_empty() {
        return false;
    }
    whitespace_norm(haystack).contains(&needle)
}

pub fn fold_words(text: &str) -> String {
    let mut out = String::new();
    let mut gap = false;
    for ch in text.chars() {
        if ch.is_alphanumeric() {
            for lower in ch.to_lowercase() {
                out.push(lower);
            }
            gap = false;
        } else if !gap && !out.is_empty() {
            out.push(' ');
            gap = true;
        }
    }
    if out.ends_with(' ') {
        out.pop();
    }
    out
}

pub fn exact_key(title: &str, body: &str) -> String {
    format!("{}\n{}", fold_words(title), fold_words(body))
}

pub fn tokens(text: &str) -> HashSet<String> {
    fold_words(text)
        .split(' ')
        .filter(|token| !token.is_empty())
        .map(str::to_string)
        .collect()
}

pub fn content_tokens(text: &str) -> HashSet<String> {
    tokens(text)
        .into_iter()
        .filter(|token| {
            token.chars().any(|ch| ch.is_ascii_digit())
                || (token.len() >= 2 && !STOP.contains(&token.as_str()))
        })
        .collect()
}

pub fn token_recall(claim: &str, span: &str) -> f64 {
    let claim_tokens = content_tokens(claim);
    if claim_tokens.is_empty() {
        return 0.0;
    }
    let span_tokens = content_tokens(span);
    let hit = claim_tokens.iter().filter(|token| span_tokens.contains(*token)).count();
    hit as f64 / claim_tokens.len() as f64
}

pub fn jaccard(left: &HashSet<String>, right: &HashSet<String>) -> f64 {
    if left.is_empty() || right.is_empty() {
        return 0.0;
    }
    let intersection = left.intersection(right).count();
    let union = left.len() + right.len() - intersection;
    intersection as f64 / union as f64
}

pub fn phrase_hit(text: &str, phrase: &str) -> bool {
    let text = text.to_lowercase();
    let phrase = phrase.to_lowercase();
    if phrase.is_empty() {
        return false;
    }
    let mut start = 0;
    while let Some(found) = text[start..].find(&phrase) {
        let at = start + found;
        if !text.is_char_boundary(at) {
            start += found + 1;
            continue;
        }
        let end = at + phrase.len();
        if end > text.len() || !text.is_char_boundary(end) {
            break;
        }
        let before_ok = text[..at]
            .chars()
            .next_back()
            .map(|ch| !ch.is_alphanumeric())
            .unwrap_or(true);
        let after_ok = text[end..]
            .chars()
            .next()
            .map(|ch| !ch.is_alphanumeric())
            .unwrap_or(true);
        if before_ok && after_ok {
            return true;
        }
        start = end;
    }
    false
}

pub fn any_phrase(text: &str, phrases: &[String]) -> bool {
    phrases.iter().any(|phrase| phrase_hit(text, phrase))
}

pub fn host_of(url: &str) -> Option<String> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    if rest.is_empty() || rest.contains(char::is_whitespace) {
        return None;
    }
    let hostport = rest.split(['/', '?', '#']).next().unwrap_or("");
    let hostport = hostport.rsplit('@').next().unwrap_or(hostport);
    if hostport.is_empty() {
        return None;
    }
    let host = if let Some(inner) = hostport.strip_prefix('[') {
        inner.split(']').next().unwrap_or("")
    } else {
        hostport.split(':').next().unwrap_or("")
    };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() {
        None
    } else {
        Some(host)
    }
}

pub fn host_matches(host: &str, suffix: &str) -> bool {
    let suffix = suffix
        .trim()
        .trim_start_matches('.')
        .to_ascii_lowercase();
    if suffix.is_empty() {
        return false;
    }
    host == suffix || host.ends_with(&format!(".{suffix}"))
}

pub fn author_missing(author: &str) -> bool {
    let text = author.trim().to_ascii_lowercase();
    text.is_empty()
        || matches!(
            text.as_str(),
            "unknown" | "n/a" | "na" | "none" | "not specified" | "unspecified" | "tbd" | "?"
        )
}

pub enum LicenceVerdict {
    Open,
    Rejected,
    Unrecognised,
    Missing,
}

pub fn licence_verdict(raw: &str) -> LicenceVerdict {
    let text = raw.trim().to_ascii_lowercase();
    if text.is_empty() {
        return LicenceVerdict::Missing;
    }
    if text.contains("all rights reserved")
        || text.contains("non-commercial")
        || text.contains("noncommercial")
        || text.contains("non commercial")
    {
        return LicenceVerdict::Rejected;
    }
    let squashed = text.replace(['_', ' '], "-");
    if squashed.contains("-nc")
        || squashed.contains("nc-")
        || squashed.contains("-nd")
        || squashed.contains("nd-")
        || phrase_hit(&text, "nc")
        || phrase_hit(&text, "nd")
    {
        return LicenceVerdict::Rejected;
    }
    let open = text.contains("public domain")
        || text.contains("public-domain")
        || text.contains("no rights reserved")
        || text.contains("cc0")
        || text.contains("cc-0")
        || squashed.contains("cc0")
        || text.contains("cc-by")
        || text.contains("cc by")
        || text.contains("creative commons attribution")
        || text.contains("creative commons by")
        || phrase_hit(&text, "mit")
        || text.contains("apache")
        || phrase_hit(&text, "bsd")
        || text.contains("mpl")
        || text.contains("odbl")
        || text.contains("open data commons")
        || text.contains("government work")
        || text.contains("u.s. government")
        || text.contains("us government");
    if open {
        LicenceVerdict::Open
    } else {
        LicenceVerdict::Unrecognised
    }
}

pub fn author_is_wikipedia(author: &str) -> bool {
    let text = author.to_ascii_lowercase();
    text.contains("wikipedia") || text.contains("wikimedia") || text.contains("wikidata")
}

pub fn title_is_wikipedia(title: &str) -> bool {
    let text = title.trim().to_ascii_lowercase();
    text == "wikipedia"
        || text.starts_with("wikipedia:")
        || text.starts_with("wikipedia -")
        || text == "wikidata"
        || text.starts_with("wikidata:")
        || text == "wikimedia"
}

pub fn mentions_wikipedia(text: &str) -> bool {
    let text = text.to_lowercase();
    phrase_hit(&text, "wikipedia") || phrase_hit(&text, "wikimedia") || phrase_hit(&text, "wikidata")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verbatim_is_exact_and_normalises_newlines_only() {
        let text = "Alpha line.\nBeta line.";
        assert!(span_in_source(text, "Beta line.", None, None).is_ok());
        assert_eq!(
            span_in_source(text, "beta line.", None, None),
            Err("span_not_verbatim")
        );
        assert!(span_in_source(text, "Beta line.", Some(12), Some(22)).is_ok());
        assert_eq!(
            span_in_source(text, "Beta line.", Some(0), Some(5)),
            Err("span_index_mismatch")
        );
        let (hash, norm) = source_text_from_bytes(b"Alpha\r\nBeta").unwrap();
        assert_eq!(norm, "Alpha\nBeta");
        assert_eq!(hash, sha256_hex(b"Alpha\r\nBeta"));
        assert!(span_in_source(&norm, "Alpha\nBeta", None, None).is_ok());
    }

    #[test]
    fn licences() {
        assert!(matches!(licence_verdict("CC BY 4.0"), LicenceVerdict::Open));
        assert!(matches!(licence_verdict("CC BY-SA 4.0"), LicenceVerdict::Open));
        assert!(matches!(licence_verdict("CC0"), LicenceVerdict::Open));
        assert!(matches!(licence_verdict("public domain"), LicenceVerdict::Open));
        assert!(matches!(licence_verdict("MIT"), LicenceVerdict::Open));
        assert!(matches!(licence_verdict("Apache-2.0"), LicenceVerdict::Open));
        assert!(matches!(
            licence_verdict("CC BY-NC 4.0"),
            LicenceVerdict::Rejected
        ));
        assert!(matches!(licence_verdict("CC BY-ND 4.0"), LicenceVerdict::Rejected));
        assert!(matches!(
            licence_verdict("All rights reserved"),
            LicenceVerdict::Rejected
        ));
        assert!(matches!(licence_verdict(""), LicenceVerdict::Missing));
        assert!(matches!(
            licence_verdict("ask the publisher"),
            LicenceVerdict::Unrecognised
        ));
    }

    #[test]
    fn phrase_does_not_match_inside_a_word() {
        assert!(phrase_hit("The reading suggests a shift.", "suggests"));
        assert!(!phrase_hit("A suggestion was filed.", "suggest"));
        assert!(phrase_hit("In my opinion the bridge is blue.", "in my opinion"));
    }

    #[test]
    fn ip_redaction_removes_the_address() {
        let raw = "see http://10.2.3.4/doc";
        let red = redact_ips(raw);
        assert!(!red.contains("10.2.3.4"));
        assert!(contains_ip(raw));
    }
}
