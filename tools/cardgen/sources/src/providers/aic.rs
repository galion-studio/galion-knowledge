// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Galion Labs

use std::collections::HashSet;

use serde_json::Value;

use crate::http::{retryable, Client};
use crate::model::Topic;

use super::{cited, passage, Outcome};

pub fn fetch(topic: &Topic, http: &Client, urls: &HashSet<String>, retrieved: &str) -> Outcome {
    let url = format!(
        "https://api.artic.edu/api/v1/artworks/search?q={}&query%5Bterm%5D%5Bis_public_domain%5D=true&limit=5&fields=id,title,artist_display,date_display,medium_display,is_public_domain,credit_line,department_title",
        enc(&topic.query)
    );
    let fetch = match http.get(&url) {
        Ok(fetch) => fetch,
        Err(err) => return Outcome::Retry(err),
    };
    if retryable(fetch.status) {
        return Outcome::Retry(format!("aic http {}", fetch.status));
    }
    if fetch.status != 200 {
        return Outcome::Miss(format!("aic http {}", fetch.status));
    }
    let value: Value = match serde_json::from_str(&fetch.body) {
        Ok(value) => value,
        Err(err) => return Outcome::Retry(format!("aic json: {err}")),
    };
    let rows = value
        .get("data")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    for row in rows {
        if row.get("is_public_domain").and_then(|v| v.as_bool()) != Some(true) {
            continue;
        }
        let Some(id) = row.get("id").and_then(|v| v.as_u64()) else {
            continue;
        };
        let title = field(&row, "title");
        if title.is_empty() {
            continue;
        }
        let artist = field(&row, "artist_display").replace('\n', ", ");
        let date = field(&row, "date_display");
        let medium = field(&row, "medium_display");
        let credit = field(&row, "credit_line");
        let department = field(&row, "department_title");
        let link = format!("https://www.artic.edu/artworks/{id}");
        let raw = serde_json::to_string(&row).unwrap_or_default();
        let text = format!(
            "Title: {title}\nArtist: {artist}\nDate: {date}\nMedium: {medium}\nDepartment: {department}\nCredit: {credit}\n{raw}"
        );
        return Outcome::Passages(vec![passage(
            "aic",
            text,
            link.clone(),
            title,
            artist,
            date,
            "CC0-1.0",
            "https://creativecommons.org/publicdomain/zero/1.0/",
            retrieved,
            "The API field is_public_domain was true. The museum's image-licensing page says public-domain images and their caption data are CC0. This passage is those catalog fields, not a prose description.".into(),
            false,
            cited(urls, &link),
        )]);
    }
    Outcome::Miss("no Art Institute public-domain record for this search".into())
}

fn field(row: &Value, name: &str) -> String {
    row.get(name)
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string()
}

fn enc(raw: &str) -> String {
    url::form_urlencoded::byte_serialize(raw.as_bytes()).collect()
}
