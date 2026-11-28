// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Galion Labs

/// Lowercase, turn punctuation into spaces, collapse whitespace.
/// Same rule the dialogue prefix uses, so a title match is stable.
pub fn normalize_title(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut space = false;
    for ch in raw.chars() {
        if ch.is_alphanumeric() {
            for c in ch.to_lowercase() {
                out.push(c);
            }
            space = false;
        } else if !space && !out.is_empty() {
            out.push(' ');
            space = true;
        }
    }
    if out.ends_with(' ') {
        out.pop();
    }
    out
}

pub fn slug_id(raw: &str) -> String {
    let norm = normalize_title(raw);
    let mut s: String = norm
        .chars()
        .map(|ch| if ch == ' ' { '-' } else { ch })
        .collect();
    if s.len() > 48 {
        s.truncate(48);
        if let Some(i) = s.rfind('-') {
            if i > 12 {
                s.truncate(i);
            }
        }
    }
    if s.is_empty() {
        "topic".to_string()
    } else {
        s
    }
}

pub fn strip_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    let mut skip: u32 = 0;
    while let Some(ch) = chars.next() {
        if ch == '<' {
            let mut tag = String::new();
            for c in chars.by_ref() {
                if c == '>' {
                    break;
                }
                tag.push(c);
            }
            let name = tag
                .trim()
                .trim_start_matches('/')
                .split_whitespace()
                .next()
                .unwrap_or("")
                .trim_start_matches('/')
                .to_ascii_lowercase();
            if name == "script" || name == "style" {
                if tag.trim_start().starts_with('/') {
                    skip = skip.saturating_sub(1);
                } else {
                    skip += 1;
                }
            }
            if matches!(
                name.as_str(),
                "p" | "div"
                    | "br"
                    | "h1"
                    | "h2"
                    | "h3"
                    | "h4"
                    | "li"
                    | "tr"
                    | "section"
                    | "blockquote"
            ) {
                out.push('\n');
            }
            continue;
        }
        if skip > 0 {
            continue;
        }
        if ch == '&' {
            let mut ent = String::new();
            while let Some(c) = chars.peek().copied() {
                if c == ';' || ent.len() > 12 {
                    break;
                }
                ent.push(c);
                chars.next();
            }
            if chars.peek() == Some(&';') {
                chars.next();
            }
            out.push_str(decode_entity(&ent));
            continue;
        }
        out.push(ch);
    }
    collapse_lines(&out)
}

fn decode_entity(ent: &str) -> &'static str {
    match ent {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" => "'",
        "nbsp" => " ",
        "#39" => "'",
        _ => " ",
    }
}

fn collapse_lines(raw: &str) -> String {
    let mut lines = Vec::new();
    for line in raw.split('\n') {
        let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if !line.is_empty() {
            lines.push(line);
        }
    }
    lines.join("\n\n")
}

pub fn cap_chars(raw: &str, max: usize) -> (String, bool) {
    let raw = raw.trim();
    if raw.chars().count() <= max {
        return (raw.to_string(), false);
    }
    let mut end = 0;
    for (i, _) in raw.char_indices() {
        if raw[..i].chars().count() >= max {
            break;
        }
        end = i;
    }
    let cut = &raw[..end];
    let stop = cut.rfind(". ").map(|i| i + 1).unwrap_or(cut.len());
    let stop = if stop > max / 2 { stop } else { cut.len() };
    (cut[..stop].trim().to_string(), true)
}

/// Gutenberg boilerplate sits before this marker. Without the marker the
/// download is not the work.
pub fn gutenberg_body(raw: &str) -> Option<String> {
    let lower = raw.to_ascii_lowercase();
    let marker = "*** start of";
    let start = lower.find(marker)?;
    let after = raw[start..].find('\n').map(|i| start + i + 1).unwrap_or(start);
    let rest = &raw[after..];
    let end_at = rest.to_ascii_lowercase().find("*** end of");
    let body = end_at.map(|i| &rest[..i]).unwrap_or(rest);
    let body = body.trim();
    if body.len() < 80 {
        None
    } else {
        Some(body.to_string())
    }
}

pub fn around_anchor(body: &str, anchor: &str, max: usize) -> (String, bool) {
    if anchor.trim().is_empty() {
        return cap_chars(body, max);
    }
    let lower_body = body.to_ascii_lowercase();
    let lower_anchor = anchor.to_ascii_lowercase();
    if let Some(i) = lower_body.find(&lower_anchor) {
        let start = body[..i].rfind("\n\n").unwrap_or(0);
        cap_chars(&body[start..], max)
    } else {
        cap_chars(body, max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_matches_punctuation_rule() {
        assert_eq!(
            normalize_title("OpenStax: Biology, section 1!"),
            "openstax biology section 1"
        );
    }

    #[test]
    fn strip_drops_tags() {
        let t = strip_html("<p>Alpha &amp; beta</p><script>no</script><p>Gamma</p>");
        assert!(t.contains("Alpha & beta"));
        assert!(t.contains("Gamma"));
        assert!(!t.contains("no"));
        assert!(!t.contains("<p>"));
    }

    #[test]
    fn gutenberg_needs_the_marker() {
        assert!(gutenberg_body("just a preface").is_none());
        let body = gutenberg_body("header\n*** START OF THE PROJECT GUTENBERG EBOOK X ***\nHello there, this is the work itself and it is long enough to keep as the passage.\n*** END OF THE PROJECT GUTENBERG EBOOK X ***\nlicense");
        let body = body.unwrap();
        assert!(body.contains("Hello there"));
        assert!(!body.to_ascii_lowercase().contains("end of the project"));
    }
}
