// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Galion Labs

use std::collections::HashSet;

use serde_json::{json, Value};

use crate::http::{retryable, Client};
use crate::licence::ntrs_rights;
use crate::model::{PASSAGE_MAX, Topic};
use crate::text::cap_chars;

use super::{cited, passage, Outcome};

pub fn fetch(topic: &Topic, http: &Client, urls: &HashSet<String>, retrieved: &str) -> Outcome {
    let body = json!({
        "page": {"size": 8, "from": 0},
        "q": topic.query
    })
    .to_string();
    let fetch = match http.post_json("https://ntrs.nasa.gov/api/citations/search", &body) {
        Ok(fetch) => fetch,
        Err(err) => return Outcome::Retry(err),
    };
    if retryable(fetch.status) {
        return Outcome::Retry(format!("ntrs http {}", fetch.status));
    }
    if fetch.status != 200 {
        return Outcome::Miss(format!("ntrs http {}", fetch.status));
    }
    let value: Value = match serde_json::from_str(&fetch.body) {
        Ok(value) => value,
        Err(err) => return Outcome::Retry(format!("ntrs json: {err}")),
    };
    let rows = value
        .get("results")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let mut passages = Vec::new();
    for row in rows {
        if passages.len() >= topic.max_passages as usize {
            break;
        }
        if row.get("distribution").and_then(|v| v.as_str()) != Some("PUBLIC") {
            continue;
        }
        let export = row
            .pointer("/exportControl/isExportControl")
            .and_then(|v| v.as_str())
            .unwrap_or("NO");
        if export.eq_ignore_ascii_case("YES") {
            continue;
        }
        let abstract_text = row.get("abstract").and_then(|v| v.as_str()).unwrap_or("");
        if abstract_text.trim().chars().count() < 80 {
            continue;
        }
        let rights = row.get("copyright").cloned().unwrap_or(Value::Null);
        let belongs = rights
            .get("belongsToUsGov")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let determination = rights
            .get("determinationType")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let Some(licence) = ntrs_rights(belongs, determination) else {
            continue;
        };
        let id = match row.get("id") {
            Some(Value::String(id)) => id.clone(),
            Some(Value::Number(id)) => id.to_string(),
            _ => continue,
        };
        let link = format!("https://ntrs.nasa.gov/citations/{id}");
        let (text, truncated) = cap_chars(abstract_text.trim(), PASSAGE_MAX);
        let author = row
            .pointer("/authorAffiliations/0/meta/author/name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let date = row
            .get("distributionDate")
            .and_then(|v| v.as_str())
            .or_else(|| row.get("submittedDate").and_then(|v| v.as_str()))
            .unwrap_or("")
            .chars()
            .take(10)
            .collect::<String>();
        let mut note = licence.note;
        if author.is_empty() {
            note.push_str(" Author field was empty.");
        }
        passages.push(passage(
            "ntrs",
            text,
            link.clone(),
            row.get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string(),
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
        Outcome::Miss("no NTRS record with a public-use determination and an abstract".into())
    } else {
        Outcome::Passages(passages)
    }
}
