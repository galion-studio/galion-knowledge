// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Galion Labs

use std::collections::HashSet;

use crate::http::Client;
use crate::model::{Passage, Topic};

mod aic;
mod europepmc;
mod gutendex;
mod nist;
mod ntrs;
mod openstax;
mod worldbank;

pub enum Outcome {
    Passages(Vec<Passage>),
    Miss(String),
    Retry(String),
}

pub struct Providers {
    openstax: openstax::OpenStax,
    gutendex: gutendex::Gutendex,
    nist: nist::Nist,
}

impl Providers {
    pub fn new() -> Self {
        Self {
            openstax: openstax::OpenStax::new(),
            gutendex: gutendex::Gutendex::new(),
            nist: nist::Nist::new(),
        }
    }

    pub fn fetch(
        &self,
        topic: &Topic,
        http: &Client,
        urls: &HashSet<String>,
        retrieved: &str,
    ) -> Outcome {
        match topic.provider.as_str() {
            "openstax" => self.openstax.fetch(topic, http, urls, retrieved),
            "europepmc" => europepmc::fetch(topic, http, urls, retrieved),
            "worldbank" => worldbank::fetch(topic, http, retrieved),
            "ntrs" => ntrs::fetch(topic, http, urls, retrieved),
            "nist" => self.nist.fetch(topic, http, retrieved),
            "gutendex" => self.gutendex.fetch(topic, http, urls, retrieved),
            "aic" => aic::fetch(topic, http, urls, retrieved),
            other => Outcome::Miss(format!("unknown provider {other}")),
        }
    }
}

pub(crate) fn cited(urls: &HashSet<String>, url: &str) -> bool {
    urls.contains(url.trim().trim_end_matches('/'))
        || urls.contains(crate::cards::canonical_url(url).as_str())
}

pub(crate) fn passage(
    provider: &str,
    text: String,
    url: String,
    source_title: String,
    author: String,
    date: String,
    licence: &str,
    licence_url: &str,
    retrieved: &str,
    note: String,
    truncated: bool,
    already_cited: bool,
) -> Passage {
    Passage {
        provider: provider.to_string(),
        text,
        url,
        source_title,
        author,
        date,
        licence: licence.to_string(),
        licence_url: licence_url.to_string(),
        retrieved: retrieved.to_string(),
        note,
        truncated,
        already_cited,
    }
}
