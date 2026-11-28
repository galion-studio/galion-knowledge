// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Galion Labs

use std::collections::HashSet;

use serde_json::Value;

use crate::http::{retryable, Client};
use crate::licence::europepmc_token;
use crate::model::{PASSAGE_MAX, Topic};
use crate::text::{cap_chars, strip_html};

use super::{cited, passage, Outcome};

pub fn fetch(topic: &Topic, http: &Client, urls: &HashSet<String>, retrieved: &str) -> Outcome {
    let url = format!(
        "https://www.ebi.ac.uk/europepmc/webservices/rest/search?query={}&format=json&resultType=core&pageSize=8",
        enc(&topic.query)
    );
    let fetch = match http.get(&url) {
        Ok(fetch) => fetch,
        Err(err) => return Outcome::Retry(err),
    };
    if retryable(fetch.status) {
        return Outcome::Retry(format!("europepmc http {}", fetch.status));
    }
    if fetch.status != 200 {
        return Outcome::Miss(format!("europepmc http {}", fetch.status));
    }
    let value: Value = match serde_json::from_str(&fetch.body) {
        Ok(value) => value,
        Err(err) => return Outcome::Retry(format!("europepmc json: {err}")),
    };
    let rows = value
        .pointer("/resultList/result")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let mut passages = Vec::new();
    for row in rows {
        if passages.len() >= topic.max_passages as usize {
            break;
        }
        let Some(licence) = row
            .get("license")
            .and_then(|v| v.as_str())
            .and_then(europepmc_token)
        else {
            continue;
        };
        let abstract_text = row
            .get("abstractText")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let text = strip_html(abstract_text);
        if text.chars().count() < 120 {
            continue;
        }
        let (text, truncated) = cap_chars(&text, PASSAGE_MAX);
        let link = article_url(&row);
        if link.is_empty() {
            continue;
        }
        let date = json_id(row.get("firstPublicationDate"))
            .or_else(|| json_id(row.get("pubYear")))
            .unwrap_or_default();
        let author = row
            .get("authorString")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let mut note = licence.note;
        if author.is_empty() {
            note.push_str(" Author field was empty.");
        }
        if date.is_empty() {
            note.push_str(" Date field was empty.");
        }
        passages.push(passage(
            "europepmc",
            text,
            link.clone(),
            strip_html(row.get("title").and_then(|v| v.as_str()).unwrap_or("")),
            author,
            date,
            &licence.code,
            &licence.url,
            retrieved,
            note.trim().to_string(),
            truncated,
            cited(urls, &link),
        ));
    }
    if passages.is_empty() {
        Outcome::Miss("no Europe PMC record with a CC-BY or CC0 abstract".into())
    } else {
        Outcome::Passages(passages)
    }
}

fn article_url(row: &Value) -> String {
    if let Some(pmcid) = json_id(row.get("pmcid")) {
        if !pmcid.is_empty() {
            return format!("https://europepmc.org/article/PMC/{pmcid}");
        }
    }
    if let Some(pmid) = json_id(row.get("pmid")) {
        if !pmid.is_empty() {
            return format!("https://europepmc.org/article/MED/{pmid}");
        }
    }
    if let Some(doi) = json_id(row.get("doi")) {
        if !doi.is_empty() {
            return format!("https://doi.org/{doi}");
        }
    }
    String::new()
}

fn json_id(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::String(text) if !text.is_empty() => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn enc(raw: &str) -> String {
    url::form_urlencoded::byte_serialize(raw.as_bytes()).collect()
}
