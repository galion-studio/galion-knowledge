// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Galion Labs

use std::collections::{HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::cards::CardIndex;
use crate::http::Client;
use crate::model::{SourceLine, Topic};
use crate::plan::{load_topics, output_is_inside_repo};
use crate::providers::{Outcome, Providers};

pub struct Summary {
    pub ok: u32,
    pub miss: u32,
    pub error: u32,
    pub skipped: u32,
}

pub struct HarvestOptions {
    pub root: PathBuf,
    pub shard: Option<String>,
    pub limit: Option<usize>,
}

pub fn harvest(options: &HarvestOptions, cards: &CardIndex) -> Result<Summary, (u8, String)> {
    if output_is_inside_repo(&options.root) {
        return Err((
            4,
            format!(
                "refusing to write inside the git checkout ({})",
                options.root.display()
            ),
        ));
    }
    let sources = options.root.join("sources");
    let cache = options.root.join("cache");
    fs::create_dir_all(&sources).map_err(|err| (2, format!("sources dir: {err}")))?;
    let http = Client::new(cache).map_err(|err| (2, err))?;
    let topics = load_topics().map_err(|err| (2, err))?;
    let retrieved = utc_date();
    let providers = Providers::new();
    let mut summary = Summary {
        ok: 0,
        miss: 0,
        error: 0,
        skipped: 0,
    };
    let shards = shard_ids(&topics, options.shard.as_deref())?;
    for shard in shards {
        let path = sources.join(format!("{shard}.jsonl"));
        let mut done = load_done(&path).map_err(|err| (2, err))?;
        summary.skipped += topics
            .iter()
            .filter(|topic| topic.shard == shard && done.contains(&topic.id))
            .count() as u32;
        let pending: Vec<&Topic> = topics
            .iter()
            .filter(|topic| topic.shard == shard && !done.contains(&topic.id))
            .collect();
        let pending = match options.limit {
            Some(limit) => pending.into_iter().take(limit).collect::<Vec<_>>(),
            None => pending,
        };
        for topic in pending {
            let outcome = fetch_with_retries(&providers, topic, &http, &cards.urls, &retrieved);
            let line = match outcome {
                Outcome::Passages(passages) => {
                    summary.ok += 1;
                    SourceLine::from_topic(topic, "ok", "", passages)
                }
                Outcome::Miss(reason) => {
                    summary.miss += 1;
                    SourceLine::from_topic(topic, "miss", &reason, Vec::new())
                }
                Outcome::Retry(reason) => {
                    summary.error += 1;
                    SourceLine::from_topic(topic, "error", &reason, Vec::new())
                }
            };
            eprintln!(
                "shard {} {} status {} passages {}",
                topic.shard,
                topic.id,
                line.status,
                line.passages.len()
            );
            append_line(&path, &line).map_err(|err| (2, err))?;
            if line.status != "error" {
                done.insert(topic.id.clone());
            }
        }
    }
    Ok(summary)
}

fn fetch_with_retries(
    providers: &Providers,
    topic: &Topic,
    http: &Client,
    urls: &HashSet<String>,
    retrieved: &str,
) -> Outcome {
    let mut wait = Duration::from_secs(2);
    let mut last = String::new();
    for _ in 0..3 {
        match providers.fetch(topic, http, urls, retrieved) {
            Outcome::Retry(reason) => {
                last = reason;
                thread::sleep(wait);
                wait = (wait * 2).min(Duration::from_secs(30));
            }
            other => return other,
        }
    }
    Outcome::Retry(last)
}

fn shard_ids(topics: &[Topic], only: Option<&str>) -> Result<Vec<String>, (u8, String)> {
    if let Some(shard) = only {
        if !topics.iter().any(|topic| topic.shard == shard) {
            return Err((2, format!("unknown shard {shard}")));
        }
        return Ok(vec![shard.to_string()]);
    }
    let mut ids: Vec<String> = topics.iter().map(|topic| topic.shard.clone()).collect();
    ids.sort();
    ids.dedup();
    Ok(ids)
}

fn load_done(path: &Path) -> Result<HashSet<String>, String> {
    if !path.exists() {
        return Ok(HashSet::new());
    }
    let text = fs::read_to_string(path).map_err(|err| format!("read {}: {err}", path.display()))?;
    let mut latest: HashMap<String, (usize, String)> = HashMap::new();
    let mut order = Vec::new();
    for (index, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let parsed: SourceLine = match serde_json::from_str(line) {
            Ok(parsed) => parsed,
            Err(_) => continue,
        };
        if !latest.contains_key(&parsed.topic_id) {
            order.push(parsed.topic_id.clone());
        }
        latest.insert(parsed.topic_id.clone(), (index, line.to_string()));
    }
    let mut kept = Vec::new();
    let mut done = HashSet::new();
    for id in order {
        let Some((_, line)) = latest.get(&id) else {
            continue;
        };
        let parsed: SourceLine = serde_json::from_str(line).map_err(|err| err.to_string())?;
        if parsed.status == "ok" || parsed.status == "miss" {
            kept.push(line.clone());
            done.insert(id);
        }
    }
    let mut body = String::new();
    for line in &kept {
        body.push_str(line);
        body.push('\n');
    }
    if body != text {
        fs::write(path, body).map_err(|err| format!("rewrite {}: {err}", path.display()))?;
    }
    Ok(done)
}

fn append_line(path: &Path, line: &SourceLine) -> Result<(), String> {
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|err| format!("open {}: {err}", path.display()))?;
    let json = serde_json::to_string(line).map_err(|err| err.to_string())?;
    file.write_all(json.as_bytes())
        .and_then(|_| file.write_all(b"\n"))
        .and_then(|_| file.flush())
        .map_err(|err| format!("write {}: {err}", path.display()))?;
    Ok(())
}

pub fn utc_date() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    let (year, month, day) = civil_from_days((secs / 86_400) as i64);
    format!("{year:04}-{month:02}-{day:02}")
}

/// Howard Hinnant's civil_from_days. `days` is days since 1970-01-01.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { y + 1 } else { y };
    (year, month as u32, day as u32)
}

#[cfg(test)]
mod tests {
    use super::civil_from_days;

    #[test]
    fn unix_epoch_is_1970() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_000), (2024, 10, 4));
    }
}
