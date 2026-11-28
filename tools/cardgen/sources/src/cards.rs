// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Galion Labs

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use crate::text::normalize_title;

#[derive(Debug, Default)]
pub struct CardIndex {
    pub titles: HashSet<String>,
    pub urls: HashSet<String>,
}

pub fn load_cards(dir: &Path) -> Result<CardIndex, String> {
    if !dir.is_dir() {
        return Err(format!("card directory not found: {}", dir.display()));
    }
    let mut index = CardIndex::default();
    let mut files = Vec::new();
    collect_json(dir, &mut files)?;
    for path in files {
        let text = fs::read_to_string(&path)
            .map_err(|err| format!("read {}: {err}", path.display()))?;
        let value: serde_json::Value = match serde_json::from_str(&text) {
            Ok(value) => value,
            Err(_) => continue,
        };
        if let Some(title) = value.get("title").and_then(|v| v.as_str()) {
            let norm = normalize_title(title);
            if !norm.is_empty() {
                index.titles.insert(norm);
            }
        }
        if let Some(sources) = value.get("sources").and_then(|v| v.as_array()) {
            for source in sources {
                if let Some(url) = source.get("url").and_then(|v| v.as_str()) {
                    if !url.is_empty() {
                        index.urls.insert(canonical_url(url));
                    }
                }
            }
        }
    }
    Ok(index)
}

fn collect_json(dir: &Path, out: &mut Vec<std::path::PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|err| format!("read {}: {err}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|err| err.to_string())?;
        let path = entry.path();
        if path.is_dir() {
            collect_json(&path, out)?;
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("json") {
            out.push(path);
        }
    }
    Ok(())
}

pub fn canonical_url(url: &str) -> String {
    let url = url.trim().trim_end_matches('/');
    let (base, _query) = url.split_once('?').unwrap_or((url, ""));
    base.trim_end_matches('/').to_string()
}
