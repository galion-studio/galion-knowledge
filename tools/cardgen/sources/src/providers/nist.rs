// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Galion Labs

use std::sync::Mutex;

use crate::http::{retryable, Client};
use crate::model::Topic;

use super::{passage, Outcome};

const LISTING: &str = "https://physics.nist.gov/cuu/Constants/Table/allascii.txt";

pub struct Nist {
    text: Mutex<Option<String>>,
}

impl Nist {
    pub fn new() -> Self {
        Self {
            text: Mutex::new(None),
        }
    }

    pub fn fetch(&self, topic: &Topic, http: &Client, retrieved: &str) -> Outcome {
        let listing = match self.listing(http) {
            Ok(listing) => listing,
            Err(outcome) => return outcome,
        };
        let wanted = collapse(&topic.query);
        let mut year = String::new();
        let mut header = String::new();
        for line in listing.lines().take(8) {
            header.push_str(line.trim());
            header.push('\n');
            if year.is_empty() {
                year = year_in(line);
            }
        }
        for line in listing.lines() {
            let Some((name, rest)) = split_quantity(line) else {
                continue;
            };
            if collapse(&name) != wanted {
                continue;
            }
            let text = format!("{header}\n{name}  {rest}");
            return Outcome::Passages(vec![passage(
                "nist",
                text,
                LISTING.into(),
                name,
                "NIST".into(),
                year,
                "US-PD",
                "",
                retrieved,
                "The CODATA listing is a United States government work published by NIST. The value is the line in that file, not a figure typed by this tool.".into(),
                false,
                false,
            )]);
        }
        Outcome::Miss(format!(
            "CODATA listing has no row named {}",
            topic.query
        ))
    }

    fn listing(&self, http: &Client) -> Result<String, Outcome> {
        if let Some(text) = self.text.lock().expect("nist").clone() {
            return Ok(text);
        }
        let fetch = http.get(LISTING).map_err(Outcome::Retry)?;
        if retryable(fetch.status) {
            return Err(Outcome::Retry(format!("nist http {}", fetch.status)));
        }
        if fetch.status != 200 {
            return Err(Outcome::Miss(format!("nist http {}", fetch.status)));
        }
        if !fetch.body.contains("CODATA") {
            return Err(Outcome::Miss("NIST file did not identify itself as CODATA".into()));
        }
        *self.text.lock().expect("nist") = Some(fetch.body.clone());
        Ok(fetch.body)
    }
}

fn split_quantity(line: &str) -> Option<(String, String)> {
    let bytes = line.as_bytes();
    let mut index = None;
    let mut i = 0;
    while i + 1 < bytes.len() {
        if bytes[i] == b' ' && bytes[i + 1] == b' ' {
            let rest = line[i..].trim_start();
            if rest.starts_with(|ch: char| ch.is_ascii_digit() || ch == '-') {
                index = Some(i);
                break;
            }
        }
        i += 1;
    }
    let index = index?;
    let name = collapse(&line[..index]);
    let rest = line[index..].trim().to_string();
    if name.len() < 8 {
        None
    } else {
        Some((name, rest))
    }
}

fn collapse(raw: &str) -> String {
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn year_in(line: &str) -> String {
    let bytes = line.as_bytes();
    for i in 0..bytes.len().saturating_sub(3) {
        if bytes[i..i + 4].iter().all(|b| b.is_ascii_digit()) {
            let year: u32 = line[i..i + 4].parse().unwrap_or(0);
            if (1990..2100).contains(&year) {
                return year.to_string();
            }
        }
    }
    String::new()
}
