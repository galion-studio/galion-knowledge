// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Galion Labs

use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::Instant;

use serde_json::{json, Value};

use crate::config::Config;
use crate::decide::{finish_work, prepare_work, Decision, ExistingCard};
use crate::draft::{LoadedDraft, SourceBody};
use crate::error::{GateError, Result};
use crate::nli::{OrtPaths, OrtScorer, Scorer};
use crate::text::{id_ok, redact_ips, source_text_from_bytes};

#[derive(Debug)]
pub struct Summary {
    pub drafts: usize,
    pub passed: usize,
    pub rejected: usize,
    pub shards: usize,
    pub nli_pairs: usize,
    pub nli_ms: Option<u128>,
    pub existing_cards: usize,
}

pub struct RunPaths {
    pub drafts: PathBuf,
    pub sources: PathBuf,
    pub schema: PathBuf,
    pub out: PathBuf,
    pub existing: Vec<PathBuf>,
    pub protect: Vec<PathBuf>,
    pub config: Config,
    pub shard_size: usize,
    pub batch_size: usize,
    pub model_dir: Option<PathBuf>,
    pub ort_dylib: Option<PathBuf>,
    pub cpu: bool,
}

pub fn run(paths: &RunPaths) -> Result<Summary> {
    if paths.shard_size == 0 || paths.batch_size == 0 {
        return Err(GateError::message("shard size and batch size must be at least 1"));
    }
    let protected = protected_roots(paths);
    if output_protected(&paths.out, &protected) {
        return Err(GateError::message(
            "refusing to write inside the knowledge tree, the source store, or the drafts",
        ));
    }
    if paths.out.join("shards").exists()
        || paths.out.join("rejects").exists()
        || paths.out.join("gate-report.jsonl").exists()
    {
        return Err(GateError::message(
            "output already has shards/, rejects/, or gate-report.jsonl",
        ));
    }
    let schema_text = fs::read_to_string(&paths.schema)?;
    let schema: Value = serde_json::from_str(&schema_text)
        .map_err(|err| GateError::message(format!("schema is not JSON ({err})")))?;
    let existing = load_existing(&paths.existing)?;
    let existing_cards = existing.len();
    let intake = load_intake(&paths.drafts, &paths.sources)?;
    let mut pieces: Vec<Piece> = Vec::new();
    let mut drafts = Vec::new();
    for row in intake {
        match row {
            Ok(draft) => {
                pieces.push(Piece::Draft(drafts.len()));
                drafts.push(draft);
            }
            Err(decision) => pieces.push(Piece::Broken(decision)),
        }
    }
    let work = prepare_work(&drafts, &paths.config);
    let nli_pairs = work.pairs.len();
    let (scores, nli_ms) = if work.pairs.is_empty() {
        (Vec::new(), None)
    } else {
        let model_dir = paths.model_dir.as_ref().ok_or_else(|| {
            GateError::message("NLI model directory is required when a draft reaches entailment")
        })?;
        let dylib = resolve_ort(model_dir, paths.ort_dylib.as_deref())?;
        let mut scorer = OrtScorer::open(OrtPaths {
            model_dir,
            dylib: &dylib,
            cpu: paths.cpu,
            batch_size: paths.batch_size,
        })?;
        let started = Instant::now();
        let scores = scorer.score_pairs(&work.pairs)?;
        (scores, Some(started.elapsed().as_millis()))
    };
    let decided = finish_work(work, &scores, &existing, &schema, &paths.config)?;
    let mut ordered = Vec::with_capacity(pieces.len());
    for piece in pieces {
        match piece {
            Piece::Broken(decision) => ordered.push(decision),
            Piece::Draft(index) => ordered.push(decided[index].clone()),
        }
    }
    let drafts_n = ordered.len();
    let passed_n = ordered.iter().filter(|decision| decision.passed()).count();
    let header = Summary {
        drafts: drafts_n,
        passed: passed_n,
        rejected: drafts_n - passed_n,
        shards: 0,
        nli_pairs,
        nli_ms,
        existing_cards,
    };
    let shards = write_outputs(&paths.out, &mut ordered, paths.shard_size, &header)?;
    let passed = ordered.iter().filter(|decision| decision.passed()).count();
    let rejected = ordered.len() - passed;
    Ok(Summary {
        drafts: ordered.len(),
        passed,
        rejected,
        shards,
        nli_pairs,
        nli_ms,
        existing_cards,
    })
}

enum Piece {
    Draft(usize),
    Broken(Decision),
}

fn protected_roots(paths: &RunPaths) -> Vec<PathBuf> {
    let mut roots = paths.protect.clone();
    roots.push(paths.sources.clone());
    if paths.drafts.is_dir() {
        roots.push(paths.drafts.clone());
    }
    roots.extend(paths.existing.iter().cloned());
    if let Some(parent) = paths.schema.parent() {
        if parent.file_name().and_then(|name| name.to_str()) == Some("data") {
            if let Some(v2) = parent.parent() {
                if v2.file_name().and_then(|name| name.to_str()) == Some("v2") {
                    roots.push(v2.to_path_buf());
                }
            }
        }
    }
    if let Ok(value) = std::env::var("GALION_HORBM_KNOWLEDGE") {
        if !value.is_empty() {
            roots.push(PathBuf::from(value));
        }
    }
    roots
}

pub fn output_protected(out: &Path, roots: &[PathBuf]) -> bool {
    let resolved = resolve_lexical(out);
    roots.iter().any(|root| {
        let root = resolve_lexical(root);
        !root.as_os_str().is_empty() && resolved.starts_with(&root)
    })
}

fn resolve_lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

pub fn resolve_under(root: &Path, rel: &str) -> std::result::Result<PathBuf, &'static str> {
    if rel.is_empty() || rel.split(['/', '\\']).any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err("source_escape");
    }
    let rel_path = Path::new(rel);
    if rel_path.is_absolute() {
        return Err("source_escape");
    }
    for component in rel_path.components() {
        if !matches!(component, Component::Normal(_)) {
            return Err("source_escape");
        }
    }
    let joined = root.join(rel_path);
    if !joined.is_file() {
        return Err("source_unreadable");
    }
    let root_canon = root.canonicalize().map_err(|_| "source_unreadable")?;
    let file_canon = joined.canonicalize().map_err(|_| "source_unreadable")?;
    if !file_canon.starts_with(&root_canon) {
        return Err("source_escape");
    }
    Ok(file_canon)
}

pub fn load_existing(dirs: &[PathBuf]) -> Result<Vec<ExistingCard>> {
    let mut cards = Vec::new();
    for dir in dirs {
        if !dir.exists() {
            return Err(GateError::message(format!(
                "existing card directory not found: {}",
                dir.display()
            )));
        }
        let mut files = Vec::new();
        collect_json(dir, &mut files)?;
        for path in files {
            let text = fs::read_to_string(&path)?;
            let Ok(value) = serde_json::from_str::<Value>(&text) else {
                continue;
            };
            let Some(id) = value.get("id").and_then(|item| item.as_str()) else {
                continue;
            };
            if !id_ok(id) {
                continue;
            }
            let title = value.get("title").and_then(|item| item.as_str()).unwrap_or("");
            let body = value.get("body").and_then(|item| item.as_str()).unwrap_or("");
            let origin = format!("existing:{}", path.display());
            cards.push(ExistingCard::from_parts(
                id.to_string(),
                title,
                body,
                origin,
            ));
        }
    }
    Ok(cards)
}

fn load_intake(drafts: &Path, sources: &Path) -> Result<Vec<std::result::Result<LoadedDraft, Decision>>> {
    if !sources.is_dir() {
        return Err(GateError::message(format!(
            "sources directory not found: {}",
            sources.display()
        )));
    }
    let mut files = Vec::new();
    if drafts.is_file() {
        files.push(drafts.to_path_buf());
    } else if drafts.is_dir() {
        collect_json(drafts, &mut files)?;
    } else {
        return Err(GateError::message(format!(
            "drafts path not found: {}",
            drafts.display()
        )));
    }
    let mut rows = Vec::new();
    for path in files {
        if path.extension().and_then(|ext| ext.to_str()) == Some("jsonl") {
            let text = fs::read_to_string(&path)?;
            for (index, line) in text.lines().enumerate() {
                let line = line.trim();
                if line.is_empty() {
                    continue;
                }
                let origin = format!("{}#{}", path.display(), index + 1);
                rows.push(parse_draft(&origin, line, sources));
            }
        } else {
            let text = fs::read_to_string(&path)?;
            rows.push(parse_draft(&path.display().to_string(), &text, sources));
        }
    }
    Ok(rows)
}

fn parse_draft(origin: &str, text: &str, sources: &Path) -> std::result::Result<LoadedDraft, Decision> {
    let draft: crate::draft::DraftFile = match serde_json::from_str(text) {
        Ok(draft) => draft,
        Err(err) => {
            return Err(Decision::reject(
                origin,
                "",
                "invalid_json",
                err.to_string(),
            ));
        }
    };
    let mut files = std::collections::BTreeMap::new();
    for stored in &draft.stored_sources {
        let loaded = match resolve_under(sources, &stored.path) {
            Err(code) => Err(code.to_string()),
            Ok(path) => match fs::read(&path) {
                Err(_) => Err("source_unreadable".to_string()),
                Ok(bytes) => match source_text_from_bytes(&bytes) {
                    Ok((sha256, text)) => Ok(SourceBody { sha256, text }),
                    Err(code) => Err(code.to_string()),
                },
            },
        };
        files.insert(stored.source_id.clone(), loaded);
    }
    Ok(LoadedDraft {
        origin: origin.to_string(),
        draft,
        files,
    })
}

fn collect_json(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    let mut names: Vec<PathBuf> = fs::read_dir(dir)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<std::io::Result<Vec<_>>>()?;
    names.sort();
    for path in names {
        if path.is_dir() {
            collect_json(&path, out)?;
        } else if matches!(
            path.extension().and_then(|ext| ext.to_str()),
            Some("json") | Some("jsonl")
        ) {
            out.push(path);
        }
    }
    Ok(())
}

fn write_outputs(out: &Path, decisions: &mut [Decision], shard_size: usize, header: &Summary) -> Result<usize> {
    let mut pass_at: Vec<usize> = decisions
        .iter()
        .enumerate()
        .filter(|(_, decision)| decision.passed())
        .map(|(index, _)| index)
        .collect();
    pass_at.sort_by(|&left, &right| {
        decisions[left]
            .id
            .cmp(&decisions[right].id)
            .then(decisions[left].origin.cmp(&decisions[right].origin))
    });
    let shard_count = if pass_at.is_empty() {
        0
    } else {
        pass_at.len().div_ceil(shard_size)
    };
    if shard_count > 1000 {
        return Err(GateError::message("more than 1000 shards; raise --shard-size"));
    }
    for (place, index) in pass_at.iter().enumerate() {
        let shard = format!("{:03}", place / shard_size);
        let decision = &mut decisions[*index];
        decision.shard = Some(shard.clone());
        let dir = out.join("shards").join(&shard);
        fs::create_dir_all(&dir)?;
        let path = dir.join(format!("{}.json", decision.id));
        if path.exists() {
            return Err(GateError::message(format!(
                "refusing to overwrite {}",
                path.display()
            )));
        }
        let mut bytes = serde_json::to_vec_pretty(decision.card.as_ref().unwrap())
            .map_err(|err| GateError::message(err.to_string()))?;
        bytes.push(b'\n');
        fs::write(path, bytes)?;
    }
    let reject_dir = out.join("rejects");
    fs::create_dir_all(&reject_dir)?;
    for (index, decision) in decisions.iter().enumerate() {
        if decision.passed() {
            continue;
        }
        let name = if id_ok(&decision.id) {
            format!("{index:04}-{}.json", decision.id)
        } else {
            format!("{index:04}.json")
        };
        let body = json!({
            "id": decision.id,
            "origin": decision.origin,
            "reasons": decision.reasons,
            "notes": decision.notes,
        });
        let mut bytes = serde_json::to_vec_pretty(&body)
            .map_err(|err| GateError::message(err.to_string()))?;
        bytes.push(b'\n');
        fs::write(reject_dir.join(name), bytes)?;
    }
    let mut report = String::new();
    report.push_str(&serde_json::to_string(&json!({
        "kind": "run",
        "drafts": header.drafts,
        "passed": header.passed,
        "rejected": header.rejected,
        "shards": shard_count,
        "nli_pairs": header.nli_pairs,
        "nli_ms": header.nli_ms,
        "existing_cards": header.existing_cards,
    })).map_err(|err| GateError::message(err.to_string()))?);
    report.push('\n');
    for decision in decisions.iter() {
        let line = json!({
            "kind": "card",
            "origin": decision.origin,
            "id": decision.id,
            "decision": if decision.passed() { "pass" } else { "reject" },
            "reasons": decision.reasons,
            "shard": decision.shard,
            "claim_type": decision.claim_type,
            "evidence_strength": decision.evidence,
            "source_class": decision.source_class,
            "notes": decision.notes,
            "nli": decision.nli,
        });
        report.push_str(&serde_json::to_string(&line).map_err(|err| GateError::message(err.to_string()))?);
        report.push('\n');
    }
    fs::write(out.join("gate-report.jsonl"), redact_ips(&report))?;
    Ok(shard_count)
}

fn resolve_ort(model_dir: &Path, flag: Option<&Path>) -> Result<PathBuf> {
    if let Some(path) = flag {
        return Ok(path.to_path_buf());
    }
    if let Ok(value) = std::env::var("ORT_DYLIB_PATH") {
        if !value.is_empty() {
            return Ok(PathBuf::from(value));
        }
    }
    let candidates = [
        model_dir.join("ort").join("libonnxruntime.so"),
        model_dir.join("libonnxruntime.so"),
    ];
    candidates
        .into_iter()
        .find(|path| path.is_file())
        .ok_or_else(|| {
            GateError::message(
                "ONNX Runtime library not found. Pass --ort or set ORT_DYLIB_PATH.",
            )
        })
}
