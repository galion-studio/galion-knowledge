// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Galion Labs

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::Deserialize;

use crate::error::{GateError, Result};
use crate::text::host_matches;

#[derive(Debug, Clone, Deserialize)]
pub struct DomainRule {
    pub suffix: String,
    pub class: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    pub min_entailment: f32,
    pub moderate_entailment: f32,
    pub strong_entailment: f32,
    pub strong_token_recall: f64,
    pub near_jaccard: f64,
    pub title_jaccard: f64,
    pub body_jaccard_with_title: f64,
    pub banned_suffixes: Vec<String>,
    pub banned_host_substrings: Vec<String>,
    pub placeholder_suffixes: Vec<String>,
    pub official_suffixes: Vec<String>,
    pub opinion_phrases: Vec<String>,
    pub interpretation_phrases: Vec<String>,
    pub ceilings: BTreeMap<String, String>,
    #[serde(default)]
    pub domain: Vec<DomainRule>,
}

impl Config {
    pub fn embedded() -> Result<Self> {
        Self::parse(include_str!("../gate.toml"))
    }

    pub fn from_path(path: &Path) -> Result<Self> {
        let text = fs::read_to_string(path)?;
        Self::parse(&text)
    }

    fn parse(text: &str) -> Result<Self> {
        let config: Self = toml::from_str(text).map_err(|err| GateError::message(err.to_string()))?;
        config.check()?;
        Ok(config)
    }

    pub fn check(&self) -> Result<()> {
        for (name, value) in [
            ("min_entailment", self.min_entailment),
            ("moderate_entailment", self.moderate_entailment),
            ("strong_entailment", self.strong_entailment),
        ] {
            if !(0.0..=1.0).contains(&value) {
                return Err(GateError::message(format!("{name} must be between 0 and 1")));
            }
        }
        if !(self.min_entailment <= self.moderate_entailment
            && self.moderate_entailment <= self.strong_entailment)
        {
            return Err(GateError::message(
                "entailment thresholds must satisfy min <= moderate <= strong",
            ));
        }
        if !(0.0..=1.0).contains(&self.strong_token_recall)
            || !(0.0..=1.0).contains(&self.near_jaccard)
            || !(0.0..=1.0).contains(&self.title_jaccard)
            || !(0.0..=1.0).contains(&self.body_jaccard_with_title)
        {
            return Err(GateError::message("jaccard and recall thresholds must be between 0 and 1"));
        }
        for class in [
            "peer_reviewed",
            "preprint",
            "official",
            "primary_text",
            "dataset",
            "scholarly_secondary",
            "house",
            "news",
            "other",
        ] {
            let ceiling = self.ceilings.get(class).ok_or_else(|| {
                GateError::message(format!("ceilings.{class} is missing"))
            })?;
            if rank(ceiling).is_none() {
                return Err(GateError::message(format!(
                    "ceilings.{class} must be none, weak, moderate, or strong"
                )));
            }
        }
        Ok(())
    }

    pub fn class_of(&self, host: &str) -> String {
        let mut best: Option<(&str, usize)> = None;
        for rule in &self.domain {
            if host_matches(host, &rule.suffix)
                && best.map(|(_, len)| rule.suffix.len() > len).unwrap_or(true)
            {
                best = Some((rule.class.as_str(), rule.suffix.len()));
            }
        }
        if let Some((class, _)) = best {
            return class.to_string();
        }
        if self
            .official_suffixes
            .iter()
            .any(|suffix| host_matches(host, suffix))
        {
            return "official".to_string();
        }
        "other".to_string()
    }

    pub fn ceiling_rank(&self, class: &str) -> u8 {
        self.ceilings
            .get(class)
            .and_then(|label| rank(label))
            .unwrap_or(1)
    }

    pub fn host_banned(&self, host: &str) -> bool {
        if self
            .banned_host_substrings
            .iter()
            .any(|part| !part.is_empty() && host.contains(&part.to_ascii_lowercase()))
        {
            return true;
        }
        self.banned_suffixes
            .iter()
            .any(|suffix| host_matches(host, suffix))
    }

    pub fn host_placeholder(&self, host: &str) -> bool {
        self.placeholder_suffixes
            .iter()
            .any(|suffix| host_matches(host, suffix))
    }
}

pub fn rank(label: &str) -> Option<u8> {
    match label {
        "none" => Some(0),
        "weak" => Some(1),
        "moderate" => Some(2),
        "strong" => Some(3),
        _ => None,
    }
}

pub fn rank_name(rank: u8) -> &'static str {
    match rank {
        3 => "strong",
        2 => "moderate",
        1 => "weak",
        _ => "none",
    }
}
