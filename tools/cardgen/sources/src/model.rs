// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Galion Labs

use serde::{Deserialize, Serialize};

pub const TOPIC_SCHEMA: &str = "galion-cardgen-topic/1";
pub const SOURCE_SCHEMA: &str = "galion-cardgen-source/1";
pub const PASSAGE_MAX: usize = 3500;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Topic {
    pub schema: String,
    pub id: String,
    pub title: String,
    pub section: String,
    pub category: String,
    pub shard: String,
    pub claim_intent: String,
    pub provider: String,
    pub query: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub book: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_index: Option<u32>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub indicator: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub indicator_name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub country: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub country_name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub anchor: String,
    pub max_passages: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Passage {
    pub provider: String,
    pub text: String,
    pub url: String,
    pub source_title: String,
    pub author: String,
    pub date: String,
    pub licence: String,
    pub licence_url: String,
    pub retrieved: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    pub truncated: bool,
    pub already_cited: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceLine {
    pub schema: String,
    pub shard: String,
    pub topic_id: String,
    pub title: String,
    pub section: String,
    pub category: String,
    pub claim_intent: String,
    /// `ok` has 1 to 3 passages. `miss` means no permitted passage.
    /// `error` is a transport failure; the next run tries that topic again.
    pub status: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub miss_reason: String,
    pub passages: Vec<Passage>,
}

impl SourceLine {
    pub fn from_topic(topic: &Topic, status: &str, reason: &str, passages: Vec<Passage>) -> Self {
        Self {
            schema: SOURCE_SCHEMA.to_string(),
            shard: topic.shard.clone(),
            topic_id: topic.id.clone(),
            title: topic.title.clone(),
            section: topic.section.clone(),
            category: topic.category.clone(),
            claim_intent: topic.claim_intent.clone(),
            status: status.to_string(),
            miss_reason: reason.to_string(),
            passages,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct AssignmentFile {
    pub shards: Vec<ShardSpec>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ShardSpec {
    pub id: String,
    pub section: String,
    pub category: String,
    pub claim_intent: String,
    #[serde(default)]
    pub provider: String,
    #[serde(default)]
    pub book: String,
    #[serde(default)]
    pub book_title: String,
    #[serde(default)]
    pub index_start: u32,
    #[serde(default)]
    pub count: u32,
    #[serde(default)]
    pub lines: String,
    #[serde(default)]
    pub indicators: Vec<NamedCode>,
    #[serde(default)]
    pub countries: Vec<NamedCode>,
    #[serde(default)]
    pub parts: Vec<PartSpec>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PartSpec {
    pub provider: String,
    #[serde(default)]
    pub book: String,
    #[serde(default)]
    pub book_title: String,
    #[serde(default)]
    pub index_start: u32,
    #[serde(default)]
    pub count: u32,
    #[serde(default)]
    pub lines: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NamedCode {
    pub code: String,
    pub name: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct QueryLine {
    pub title: String,
    pub query: String,
    #[serde(default)]
    pub anchor: String,
}
