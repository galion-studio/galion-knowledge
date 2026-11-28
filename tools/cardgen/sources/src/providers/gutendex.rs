// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Galion Labs

use std::collections::HashSet;
use std::sync::Mutex;

use serde_json::Value;

use crate::http::{retryable, Client};
use crate::model::{PASSAGE_MAX, Topic};
use crate::text::{around_anchor, gutenberg_body};

use super::{cited, passage, Outcome};

pub struct Gutendex {
    robots: Mutex<Option<String>>,
}

impl Gutendex {
    pub fn new() -> Self {
        Self {
            robots: Mutex::new(None),
        }
    }

    pub fn fetch(
        &self,
        topic: &Topic,
        http: &Client,
        urls: &HashSet<String>,
        retrieved: &str,
    ) -> Outcome {
        let url = format!(
            "https://gutendex.com/books?search={}",
            enc(&topic.query)
        );
        let fetch = match http.get(&url) {
            Ok(fetch) => fetch,
            Err(err) => return Outcome::Retry(err),
        };
        if retryable(fetch.status) || fetch.status == 403 {
            return Outcome::Retry(format!("gutendex http {}", fetch.status));
        }
        if fetch.status != 200 {
            return Outcome::Miss(format!("gutendex http {}", fetch.status));
        }
        let value: Value = match serde_json::from_str(&fetch.body) {
            Ok(value) => value,
            Err(err) => return Outcome::Retry(format!("gutendex json: {err}")),
        };
        let rows = value
            .get("results")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let mut saw_copyright = false;
        for row in rows.iter().take(5) {
            match row.get("copyright").and_then(|v| v.as_bool()) {
                Some(false) => {}
                Some(true) => {
                    saw_copyright = true;
                    continue;
                }
                None => continue,
            }
            let Some(text_url) = plain_text_url(row.get("formats")) else {
                continue;
            };
            let text_url = https_gutenberg(&text_url);
            if let Some(path) = url::Url::parse(&text_url)
                .ok()
                .filter(|u| u.host_str() == Some("www.gutenberg.org"))
                .map(|u| u.path().to_string())
            {
                if self.robots_block(http, &path) {
                    return Outcome::Miss(format!(
                        "gutenberg robots.txt disallows {path}"
                    ));
                }
            }
            let book = match http.get(&text_url) {
                Ok(book) => book,
                Err(err) => return Outcome::Retry(err),
            };
            if retryable(book.status) || book.status == 403 {
                return Outcome::Retry(format!("gutenberg http {}", book.status));
            }
            if book.status != 200 {
                continue;
            }
            let Some(body) = gutenberg_body(&book.body) else {
                continue;
            };
            let (text, truncated) = around_anchor(&body, &topic.anchor, PASSAGE_MAX);
            if text.chars().count() < 200 {
                continue;
            }
            let author = row
                .pointer("/authors/0/name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let title = row
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let id = row.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
            let page = if id == 0 {
                text_url.clone()
            } else {
                format!("https://www.gutenberg.org/ebooks/{id}")
            };
            let mut note = "Gutendex copyright flag was false. Gutendex did not give a publication date, so date is empty.".to_string();
            if author.is_empty() {
                note.push_str(" Author field was empty.");
            }
            return Outcome::Passages(vec![passage(
                "gutendex",
                text,
                page.clone(),
                title,
                author,
                String::new(),
                "PD",
                "",
                retrieved,
                note,
                truncated,
                cited(urls, &page),
            )]);
        }
        if saw_copyright {
            Outcome::Miss("gutendex hits were copyrighted or had no plain text".into())
        } else {
            Outcome::Miss("gutendex returned no public-domain plain text".into())
        }
    }

    fn robots_block(&self, http: &Client, path: &str) -> bool {
        let body = {
            let mut guard = self.robots.lock().expect("robots");
            if guard.is_none() {
                let fetched = http
                    .get("https://www.gutenberg.org/robots.txt")
                    .ok()
                    .filter(|fetch| fetch.status == 200)
                    .map(|fetch| fetch.body)
                    .unwrap_or_default();
                *guard = Some(fetched);
            }
            guard.clone().unwrap_or_default()
        };
        if body.is_empty() {
            return false;
        }
        star_disallows(&body, path)
    }
}

fn plain_text_url(formats: Option<&serde_json::Value>) -> Option<String> {
    let formats = formats?.as_object()?;
    for key in [
        "text/plain; charset=utf-8",
        "text/plain; charset=us-ascii",
        "text/plain",
    ] {
        if let Some(url) = formats.get(key).and_then(|v| v.as_str()) {
            return Some(url.to_string());
        }
    }
    formats.iter().find_map(|(key, value)| {
        if key.starts_with("text/plain") {
            value.as_str().map(|s| s.to_string())
        } else {
            None
        }
    })
}

fn https_gutenberg(url: &str) -> String {
    url.replacen("http://www.gutenberg.org", "https://www.gutenberg.org", 1)
        .replacen("http://gutenberg.org", "https://www.gutenberg.org", 1)
}

fn star_disallows(robots: &str, path: &str) -> bool {
    let mut in_star = false;
    let mut deny_len = 0usize;
    let mut allow_len = 0usize;
    let mut denied = false;
    for line in robots.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        let value = value.trim();
        if key == "user-agent" {
            in_star = value == "*";
        } else if in_star && key == "disallow" && !value.is_empty() && path.starts_with(value) && value.len() >= deny_len
        {
            denied = true;
            deny_len = value.len();
        } else if in_star && key == "allow" && path.starts_with(value) && value.len() >= allow_len {
            allow_len = value.len();
        }
    }
    denied && allow_len < deny_len
}

fn enc(raw: &str) -> String {
    url::form_urlencoded::byte_serialize(raw.as_bytes()).collect()
}
