// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Galion Labs

use serde_json::Value;

use crate::http::{retryable, Client};
use crate::model::Topic;

use super::{passage, Outcome};

const TERMS: &str = "https://www.worldbank.org/ext/en/legal/terms-conditions/datasets";

pub fn fetch(topic: &Topic, http: &Client, retrieved: &str) -> Outcome {
    if topic.indicator.is_empty() || topic.country.is_empty() {
        return Outcome::Miss("worldbank topic is missing an indicator or country".into());
    }
    let meta_url = format!(
        "https://api.worldbank.org/v2/indicator/{}?format=json",
        enc(&topic.indicator)
    );
    let meta = match http.get(&meta_url) {
        Ok(meta) => meta,
        Err(err) => return Outcome::Retry(err),
    };
    if retryable(meta.status) {
        return Outcome::Retry(format!("worldbank metadata http {}", meta.status));
    }
    if meta.status != 200 {
        return Outcome::Miss(format!("worldbank metadata http {}", meta.status));
    }
    let meta_json: Value = match serde_json::from_str(&meta.body) {
        Ok(value) => value,
        Err(err) => return Outcome::Retry(format!("worldbank metadata json: {err}")),
    };
    let source = meta_json
        .get(1)
        .and_then(|v| v.get(0))
        .and_then(|row| row.get("sourceOrganization"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if !world_bank_produced(source) {
        return Outcome::Miss(format!(
            "indicator {} is not a World Bank-produced series ({source})",
            topic.indicator
        ));
    }
    let data_url = format!(
        "https://api.worldbank.org/v2/country/{}/indicator/{}?format=json&mrnev=1",
        enc(&topic.country),
        enc(&topic.indicator)
    );
    let data = match http.get(&data_url) {
        Ok(data) => data,
        Err(err) => return Outcome::Retry(err),
    };
    if retryable(data.status) {
        return Outcome::Retry(format!("worldbank data http {}", data.status));
    }
    if data.status != 200 {
        return Outcome::Miss(format!("worldbank data http {}", data.status));
    }
    let parsed: Value = match serde_json::from_str(&data.body) {
        Ok(value) => value,
        Err(err) => return Outcome::Retry(format!("worldbank data json: {err}")),
    };
    let row = parsed
        .get(1)
        .and_then(|v| v.get(0))
        .cloned()
        .unwrap_or(Value::Null);
    if row.get("value").map(|v| v.is_null()).unwrap_or(true) {
        return Outcome::Miss(format!(
            "worldbank returned no value for {} {}",
            topic.indicator, topic.country
        ));
    }
    let year = row.get("date").and_then(|v| v.as_str()).unwrap_or("");
    let country = row
        .pointer("/country/value")
        .and_then(|v| v.as_str())
        .unwrap_or(&topic.country_name);
    let indicator = row
        .pointer("/indicator/value")
        .and_then(|v| v.as_str())
        .unwrap_or(&topic.indicator_name);
    let value = row.get("value").cloned().unwrap_or(Value::Null);
    let updated = parsed
        .get(0)
        .and_then(|v| v.get("lastupdated"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let text = format!(
        "{country}: {indicator} ({}) for {year}: {value}. World Bank API lastupdated {updated}.\n{body}",
        topic.indicator,
        body = data.body.trim()
    );
    Outcome::Passages(vec![passage(
        "worldbank",
        text,
        data_url,
        format!("{indicator}, {country}"),
        "World Bank".into(),
        year.to_string(),
        "CC-BY-4.0",
        "https://creativecommons.org/licenses/by/4.0/",
        retrieved,
        format!(
            "Dataset terms: {TERMS}. Attribution: The World Bank: {indicator}: {source}."
        ),
        false,
        false,
    )])
}

fn world_bank_produced(source: &str) -> bool {
    let lower = source.to_ascii_lowercase();
    if !lower.contains("world bank") {
        return false;
    }
    const OTHERS: &[&str] = &[
        "oecd",
        "unesco",
        "world health",
        "unicef",
        "fao",
        "international labour",
        "international monetary",
        "united nations",
        "eurostat",
        "iea",
    ];
    !OTHERS.iter().any(|name| lower.contains(name))
}

fn enc(raw: &str) -> String {
    url::form_urlencoded::byte_serialize(raw.as_bytes()).collect()
}
