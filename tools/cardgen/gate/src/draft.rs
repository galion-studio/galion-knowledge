// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Galion Labs

use serde::Deserialize;

/// One generated card plus the stored sources it claims to quote.
///
/// The card fields follow Knowledge V2. `claims` and `views` carry the
/// quoted spans. Those spans are not written onto the published card,
/// because the schema rejects unknown fields.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DraftFile {
    pub card: DraftCard,
    #[serde(default)]
    pub claims: Vec<DraftClaim>,
    #[serde(default)]
    pub stored_sources: Vec<StoredSource>,
    #[serde(default)]
    pub views: Vec<DraftView>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
#[allow(dead_code)]
pub struct DraftCard {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub section: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub claim_type: String,
    #[serde(default)]
    pub sources: Vec<CardSource>,
    #[serde(default)]
    pub evidence_strength: String,
    #[serde(default)]
    pub said_by: String,
    #[serde(default)]
    pub as_of_date: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub contested_views: Vec<serde_json::Value>,
    #[serde(default)]
    pub related: Vec<String>,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub read_time_min: Option<u64>,
    #[serde(default)]
    pub legacy: Option<serde_json::Value>,
    #[serde(default)]
    pub history: Vec<serde_json::Value>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CardSource {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub accessed: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoredSource {
    pub source_id: String,
    pub path: String,
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub accessed: String,
    #[serde(default)]
    pub licence: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DraftClaim {
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub span: String,
    #[serde(default)]
    pub source_id: String,
    #[serde(default)]
    pub byte_start: Option<usize>,
    #[serde(default)]
    pub byte_end: Option<usize>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DraftView {
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub source_id: String,
    #[serde(default)]
    pub span: String,
    #[serde(default)]
    pub byte_start: Option<usize>,
    #[serde(default)]
    pub byte_end: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct SourceBody {
    pub sha256: String,
    pub text: String,
}

#[derive(Debug)]
pub struct LoadedDraft {
    pub origin: String,
    pub draft: DraftFile,
    /// `source_id` to the file the gate read, or a reason code when it could not.
    pub files: std::collections::BTreeMap<String, std::result::Result<SourceBody, String>>,
}
