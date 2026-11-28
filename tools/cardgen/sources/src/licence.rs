// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Galion Labs

/// A licence we are willing to store. Anything with a non-commercial or
/// no-derivatives term is refused. An empty or unknown licence is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Licence {
    pub code: String,
    pub url: String,
    pub note: String,
}

pub fn creative_commons_url(raw: &str) -> Option<Licence> {
    let url = raw.trim();
    if url.is_empty() {
        return None;
    }
    let lower = url.to_ascii_lowercase().replace("https://", "http://");
    if !lower.contains("creativecommons.org/licenses/")
        && !lower.contains("creativecommons.org/publicdomain/")
    {
        return None;
    }
    if lower.contains("/by-nc") || lower.contains("/by-nd") || lower.contains("noncommercial") {
        return None;
    }
    let https = url.replace("http://creativecommons.org", "https://creativecommons.org");
    let code = if lower.contains("/publicdomain/zero/") || lower.contains("/publicdomain/mark/") {
        "CC0-1.0".to_string()
    } else if let Some(rest) = lower.split("/licenses/").nth(1) {
        let kind = rest.split('/').next().unwrap_or("");
        let ver = rest.split('/').nth(1).unwrap_or("");
        match kind {
            "by" => format!("CC-BY-{ver}"),
            "by-sa" => format!("CC-BY-SA-{ver}"),
            "zero" => "CC0-1.0".to_string(),
            _ => return None,
        }
    } else {
        return None;
    };
    if code.ends_with('-') || code.contains("nc") {
        return None;
    }
    Some(Licence {
        code,
        url: https,
        note: String::new(),
    })
}

/// Europe PMC puts a short token in `license`, not a URL.
pub fn europepmc_token(raw: &str) -> Option<Licence> {
    let flat_source = raw.trim().to_ascii_lowercase();
    let tokens = flat_source
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>();
    if tokens.is_empty() {
        return None;
    }
    const BANNED: &[&str] = &[
        "nc",
        "nd",
        "noncommercial",
        "non",
        "noderivatives",
        "noderivs",
    ];
    if tokens.iter().any(|token| BANNED.contains(token)) {
        return None;
    }
    let flat = tokens.join(" ");
    let code = if flat == "cc by" {
        "CC-BY"
    } else if flat == "cc by sa" {
        "CC-BY-SA"
    } else if flat == "cc0" || flat == "cc zero" || flat == "cc0 1 0" {
        "CC0"
    } else {
        return None;
    };
    Some(Licence {
        code: code.to_string(),
        url: String::new(),
        note: format!("Europe PMC license field was \"{raw}\" and did not name a version."),
    })
}

pub fn ntrs_rights(belongs_to_us_gov: bool, determination: &str) -> Option<Licence> {
    let det = determination.trim();
    let upper = det.to_ascii_uppercase();
    if upper.contains("COPYRIGHT") {
        return None;
    }
    if upper == "OTHER" || upper.is_empty() {
        if !belongs_to_us_gov {
            return None;
        }
    }
    if belongs_to_us_gov {
        return Some(Licence {
            code: "US-PD".to_string(),
            url: String::new(),
            note: format!(
                "NTRS says this record belongs to the U.S. government. determinationType={det}."
            ),
        });
    }
    match upper.as_str() {
        "PUBLIC_USE_PERMITTED" | "GOV_PUBLIC_USE_PERMITTED" => Some(Licence {
            code: upper,
            url: String::new(),
            note: "Licence is the NTRS copyright determination on this record, not a Creative Commons licence."
                .to_string(),
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_noncommercial_openstax() {
        assert!(creative_commons_url("http://creativecommons.org/licenses/by-nc-sa/4.0/").is_none());
        assert!(creative_commons_url("https://creativecommons.org/licenses/by-nd/4.0/").is_none());
    }

    #[test]
    fn accepts_by_and_zero() {
        let by = creative_commons_url("http://creativecommons.org/licenses/by/4.0/").unwrap();
        assert_eq!(by.code, "CC-BY-4.0");
        assert!(by.url.starts_with("https://"));
        let zero =
            creative_commons_url("https://creativecommons.org/publicdomain/zero/1.0/").unwrap();
        assert_eq!(zero.code, "CC0-1.0");
    }

    #[test]
    fn europepmc_tokens() {
        assert_eq!(europepmc_token("cc by").unwrap().code, "CC-BY");
        assert!(europepmc_token("cc by-nc-sa").is_none());
        assert!(europepmc_token("cc by-nd").is_none());
        assert!(europepmc_token("").is_none());
        assert_eq!(europepmc_token("cc0").unwrap().code, "CC0");
    }

    #[test]
    fn ntrs_only_named_permissions() {
        assert!(ntrs_rights(false, "OTHER").is_none());
        assert!(ntrs_rights(false, "MAY_INCLUDE_COPYRIGHT_MATERIAL").is_none());
        assert_eq!(
            ntrs_rights(false, "PUBLIC_USE_PERMITTED").unwrap().code,
            "PUBLIC_USE_PERMITTED"
        );
        assert_eq!(ntrs_rights(true, "OTHER").unwrap().code, "US-PD");
    }
}
