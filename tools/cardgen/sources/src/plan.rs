// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Galion Labs

use std::collections::{HashSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use crate::cards::CardIndex;
use crate::model::{AssignmentFile, PartSpec, QueryLine, ShardSpec, Topic, TOPIC_SCHEMA};
use crate::text::normalize_title;

const CATEGORIES: &[&str] = &[
    "science",
    "history",
    "philosophy",
    "nature",
    "medicine",
    "mathematics",
    "geography",
    "technology",
    "arts",
    "society",
    "law",
    "biology",
    "physics",
    "cosmology",
    "astronomy",
    "earth",
    "climate",
    "economics",
    "psychology",
    "politics",
    "religion",
    "method",
    "measurement",
    "chemistry",
    "development",
    "language",
    "everyday",
];

pub fn data_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")
}

pub fn plan_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("plan")
}

pub fn default_cards() -> PathBuf {
    let from_manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .join("v2/data/cards");
    if from_manifest.is_dir() {
        from_manifest
    } else {
        PathBuf::from("v2/data/cards")
    }
}

pub fn load_topics() -> Result<Vec<Topic>, String> {
    let path = data_dir().join("shards.json");
    let text = fs::read_to_string(&path).map_err(|err| format!("read {}: {err}", path.display()))?;
    let assignment: AssignmentFile =
        serde_json::from_str(&text).map_err(|err| format!("parse {}: {err}", path.display()))?;
    let mut topics = Vec::new();
    for shard in &assignment.shards {
        topics.extend(expand_shard(shard)?);
    }
    Ok(topics)
}

fn expand_shard(shard: &ShardSpec) -> Result<Vec<Topic>, String> {
    let parts = if shard.parts.is_empty() {
        vec![PartSpec {
            provider: shard.provider.clone(),
            book: shard.book.clone(),
            book_title: shard.book_title.clone(),
            index_start: shard.index_start,
            count: shard.count,
            lines: shard.lines.clone(),
        }]
    } else {
        shard.parts.clone()
    };
    let mut topics = Vec::new();
    for part in parts {
        topics.extend(expand_part(shard, &part)?);
    }
    if topics.len() != 100 {
        return Err(format!(
            "shard {} produced {} topics, expected 100",
            shard.id,
            topics.len()
        ));
    }
    for (index, topic) in topics.iter_mut().enumerate() {
        topic.shard = shard.id.clone();
        topic.id = format!(
            "world.{}.s{}.{}-{:03}",
            shard.category,
            shard.id,
            short_provider(&topic.provider),
            index
        );
    }
    Ok(topics)
}

fn expand_part(shard: &ShardSpec, part: &PartSpec) -> Result<Vec<Topic>, String> {
    match part.provider.as_str() {
        "openstax" => openstax_topics(shard, part),
        "worldbank" => worldbank_topics(shard),
        "europepmc" | "ntrs" | "nist" | "gutendex" | "aic" => line_topics(shard, part),
        other => Err(format!("shard {}: unknown provider {other}", shard.id)),
    }
}

fn openstax_topics(shard: &ShardSpec, part: &PartSpec) -> Result<Vec<Topic>, String> {
    if part.book.is_empty() || part.count == 0 {
        return Err(format!("shard {}: openstax part needs book and count", shard.id));
    }
    let mut out = Vec::new();
    for offset in 0..part.count {
        let page_index = part.index_start + offset;
        out.push(base(
            shard,
            "openstax",
            format!(
                "OpenStax {}, section {page_index:03}",
                part.book_title
            ),
            String::new(),
            1,
        ));
        let last = out.last_mut().unwrap();
        last.book = part.book.clone();
        last.page_index = Some(page_index);
    }
    Ok(out)
}

fn worldbank_topics(shard: &ShardSpec) -> Result<Vec<Topic>, String> {
    if shard.indicators.is_empty() || shard.countries.is_empty() {
        return Err(format!("shard {}: worldbank needs indicators and countries", shard.id));
    }
    let mut out = Vec::new();
    for indicator in &shard.indicators {
        for country in &shard.countries {
            out.push(base(
                shard,
                "worldbank",
                format!("World Bank: {}, {}", indicator.name, country.name),
                indicator.code.clone(),
                1,
            ));
            let last = out.last_mut().unwrap();
            last.indicator = indicator.code.clone();
            last.indicator_name = indicator.name.clone();
            last.country = country.code.clone();
            last.country_name = country.name.clone();
        }
    }
    Ok(out)
}

fn line_topics(shard: &ShardSpec, part: &PartSpec) -> Result<Vec<Topic>, String> {
    if part.lines.is_empty() {
        return Err(format!(
            "shard {}: {} needs a lines file",
            shard.id, part.provider
        ));
    }
    let path = data_dir().join(&part.lines);
    let text = fs::read_to_string(&path).map_err(|err| format!("read {}: {err}", path.display()))?;
    let max = match part.provider.as_str() {
        "europepmc" | "ntrs" => 3,
        _ => 1,
    };
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let row: QueryLine = serde_json::from_str(line)
            .map_err(|err| format!("{} line {}: {err}", path.display(), n + 1))?;
        let mut topic = base(shard, &part.provider, row.title, row.query, max);
        topic.anchor = row.anchor;
        out.push(topic);
    }
    Ok(out)
}

fn base(shard: &ShardSpec, provider: &str, title: String, query: String, max: u8) -> Topic {
    Topic {
        schema: TOPIC_SCHEMA.to_string(),
        id: String::new(),
        title,
        section: shard.section.clone(),
        category: shard.category.clone(),
        shard: shard.id.clone(),
        claim_intent: shard.claim_intent.clone(),
        provider: provider.to_string(),
        query,
        book: String::new(),
        page_index: None,
        indicator: String::new(),
        indicator_name: String::new(),
        country: String::new(),
        country_name: String::new(),
        anchor: String::new(),
        max_passages: max,
    }
}

fn short_provider(provider: &str) -> &str {
    match provider {
        "openstax" => "os",
        "europepmc" => "epmc",
        "worldbank" => "wb",
        "gutendex" => "gut",
        other => other,
    }
}

pub fn validate(topics: &[Topic], cards: &CardIndex) -> Result<(), String> {
    if topics.len() != 4200 {
        return Err(format!("topic count is {}, expected 4200", topics.len()));
    }
    let mut by_shard: HashMap<String, usize> = HashMap::new();
    let mut ids = HashSet::new();
    let mut titles = HashSet::new();
    let mut problems = Vec::new();
    for topic in topics {
        *by_shard.entry(topic.shard.clone()).or_default() += 1;
        if !ids.insert(topic.id.clone()) {
            problems.push(format!("duplicate id {}", topic.id));
        }
        if topic.section != "world" {
            problems.push(format!("{} section is {}", topic.id, topic.section));
        }
        if !CATEGORIES.contains(&topic.category.as_str()) {
            problems.push(format!("{} category {} is not in the catalog", topic.id, topic.category));
        }
        if !matches!(
            topic.claim_intent.as_str(),
            "fact" | "interpretation" | "opinion" | "contested"
        ) {
            problems.push(format!("{} bad claim_intent", topic.id));
        }
        let norm = normalize_title(&topic.title);
        if norm.is_empty() {
            problems.push(format!("{} empty title", topic.id));
        } else if !titles.insert(norm.clone()) {
            problems.push(format!("duplicate title {}", topic.title));
        } else if cards.titles.contains(&norm) {
            problems.push(format!("title already a card: {}", topic.title));
        }
        if !valid_id(&topic.id) {
            problems.push(format!("id does not match the card slug rule: {}", topic.id));
        }
    }
    if by_shard.len() != 42 {
        problems.push(format!("shard count is {}", by_shard.len()));
    }
    for n in 1..=42 {
        let id = format!("{n:03}");
        match by_shard.get(&id).copied() {
            Some(100) => {}
            Some(count) => problems.push(format!("shard {id} has {count} topics")),
            None => problems.push(format!("shard {id} is missing")),
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        let shown = problems.iter().take(12).cloned().collect::<Vec<_>>().join("\n");
        Err(format!(
            "{} plan problems\n{shown}",
            problems.len()
        ))
    }
}

fn valid_id(id: &str) -> bool {
    let mut prev_sep = true;
    for ch in id.chars() {
        if ch == '.' || ch == '-' {
            if prev_sep {
                return false;
            }
            prev_sep = true;
        } else if ch.is_ascii_digit() || ch.is_ascii_lowercase() {
            prev_sep = false;
        } else {
            return false;
        }
    }
    !prev_sep && !id.is_empty()
}

pub fn write_plan(cards: &CardIndex) -> Result<usize, String> {
    let topics = load_topics()?;
    validate(&topics, cards)?;
    let dir = plan_dir();
    fs::create_dir_all(&dir).map_err(|err| format!("plan dir: {err}"))?;
    let mut by_shard: HashMap<String, Vec<&Topic>> = HashMap::new();
    for topic in &topics {
        by_shard.entry(topic.shard.clone()).or_default().push(topic);
    }
    for (shard, rows) in &by_shard {
        let path = dir.join(format!("{shard}.jsonl"));
        let mut body = String::new();
        for row in rows {
            body.push_str(&serde_json::to_string(row).map_err(|err| err.to_string())?);
            body.push('\n');
        }
        fs::write(&path, body).map_err(|err| format!("write {}: {err}", path.display()))?;
    }
    confirm_files(&topics)?;
    Ok(topics.len())
}

pub fn check_plan(cards: &CardIndex) -> Result<usize, String> {
    let topics = load_topics()?;
    validate(&topics, cards)?;
    if plan_dir().join("001.jsonl").is_file() {
        confirm_files(&topics)?;
    }
    Ok(topics.len())
}

fn confirm_files(topics: &[Topic]) -> Result<(), String> {
    let mut on_disk = Vec::new();
    for n in 1..=42 {
        let path = plan_dir().join(format!("{n:03}.jsonl"));
        let text = fs::read_to_string(&path).map_err(|err| format!("read {}: {err}", path.display()))?;
        for (i, line) in text.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let topic: Topic = serde_json::from_str(line).map_err(|err| {
                format!("{} line {}: {err}", path.display(), i + 1)
            })?;
            on_disk.push(topic);
        }
    }
    if on_disk.len() != topics.len() {
        return Err(format!(
            "plan files have {} lines, assignment expands to {}",
            on_disk.len(),
            topics.len()
        ));
    }
    for (file_topic, built) in on_disk.iter().zip(topics.iter()) {
        if file_topic.id != built.id || file_topic.title != built.title {
            return Err(format!(
                "plan file drifted at {}: file has {}, assignment has {}",
                built.shard, file_topic.id, built.id
            ));
        }
    }
    Ok(())
}

pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

pub fn output_is_inside_repo(root: &Path) -> bool {
    let repo = fs::canonicalize(repo_root()).unwrap_or_else(|_| repo_root());
    let candidate = if root.exists() {
        fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf())
    } else if let Some(parent) = root.parent() {
        fs::canonicalize(parent)
            .map(|dir| dir.join(root.file_name().unwrap_or_default()))
            .unwrap_or_else(|_| root.to_path_buf())
    } else {
        root.to_path_buf()
    };
    candidate.starts_with(&repo)
}
