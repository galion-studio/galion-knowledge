// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Galion Labs

use std::collections::{HashMap, HashSet};

use serde::Serialize;
use serde_json::{json, Value};

use crate::config::{rank_name, Config};
use crate::draft::{LoadedDraft, StoredSource};
use crate::error::{GateError, Result};
use crate::nli::{NliPair, NliScore};
use crate::text::{
    accessed_ok, any_phrase, author_is_wikipedia, author_missing, contains_ip,
    contains_whitespace_norm, date_ok, exact_key, host_of, id_ok, jaccard, licence_verdict,
    mentions_wikipedia, redact_ips, span_in_source, title_is_wikipedia, token_recall, tokens,
    LicenceVerdict,
};

#[derive(Debug, Clone, Serialize)]
pub struct Reason {
    pub code: String,
    pub detail: String,
}

#[derive(Debug, Clone)]
pub struct Decision {
    pub origin: String,
    pub id: String,
    pub reasons: Vec<Reason>,
    pub card: Option<Value>,
    pub claim_type: Option<String>,
    pub evidence: Option<String>,
    pub source_class: Option<String>,
    pub notes: Vec<String>,
    pub nli: Vec<NliScore>,
    pub shard: Option<String>,
    pub norm: String,
    pub title_tokens: HashSet<String>,
    pub body_tokens: HashSet<String>,
}

impl Decision {
    pub fn passed(&self) -> bool {
        self.reasons.is_empty() && self.card.is_some()
    }

    pub fn codes(&self) -> Vec<&str> {
        self.reasons.iter().map(|reason| reason.code.as_str()).collect()
    }

    pub fn reject(
        origin: impl Into<String>,
        id: impl Into<String>,
        code: &str,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            origin: origin.into(),
            id: id.into(),
            reasons: vec![reason(code, detail)],
            card: None,
            claim_type: None,
            evidence: None,
            source_class: None,
            notes: Vec::new(),
            nli: Vec::new(),
            shard: None,
            norm: String::new(),
            title_tokens: HashSet::new(),
            body_tokens: HashSet::new(),
        }
    }
}

#[derive(Clone)]
struct OutSource {
    source_id: String,
    title: String,
    url: String,
    author: String,
    date: String,
    accessed: String,
    note: String,
    class: String,
}

struct Item {
    pair_index: usize,
    class: String,
    recall: f64,
    opinion: bool,
    interpretation: bool,
    premise: String,
    hypothesis: String,
    view: bool,
}

struct OutView {
    label: String,
    summary: String,
    status: String,
    source_id: String,
}

struct Pending {
    origin: String,
    id: String,
    title: String,
    section: String,
    category: String,
    summary: String,
    body: String,
    related: Vec<String>,
    aliases: Vec<String>,
    tags: Vec<String>,
    said_by: String,
    as_of_date: String,
    draft_type: String,
    notes: Vec<String>,
    sources: Vec<OutSource>,
    views: Vec<OutView>,
    items: Vec<Item>,
}

enum Pre {
    Reject(Decision),
    Ready(Pending),
}

pub struct Work {
    pub pairs: Vec<NliPair>,
    slots: Vec<Slot>,
}

enum Slot {
    Done(Decision),
    Ready(Pending),
}

pub fn prepare_work(drafts: &[LoadedDraft], config: &Config) -> Work {
    let mut pairs = Vec::new();
    let mut slots = Vec::with_capacity(drafts.len());
    for loaded in drafts {
        match precheck(loaded, config) {
            Pre::Reject(decision) => slots.push(Slot::Done(decision)),
            Pre::Ready(mut pending) => {
                for item in &mut pending.items {
                    item.pair_index = pairs.len();
                    pairs.push(NliPair {
                        premise: item.premise.clone(),
                        hypothesis: item.hypothesis.clone(),
                    });
                }
                slots.push(Slot::Ready(pending));
            }
        }
    }
    Work { pairs, slots }
}

pub fn finish_work(
    work: Work,
    scores: &[NliScore],
    existing: &[ExistingCard],
    schema: &Value,
    config: &Config,
) -> Result<Vec<Decision>> {
    if scores.len() != work.pairs.len() {
        return Err(GateError::message(format!(
            "NLI returned {} scores for {} pairs",
            scores.len(),
            work.pairs.len()
        )));
    }
    let validator = jsonschema::options()
        .with_draft(jsonschema::Draft::Draft202012)
        .build(schema)
        .map_err(|err| GateError::message(format!("schema could not be compiled ({err})")))?;
    let mut decisions = Vec::with_capacity(work.slots.len());
    let mut ready_at = Vec::new();
    for slot in work.slots {
        match slot {
            Slot::Done(decision) => decisions.push(decision),
            Slot::Ready(pending) => {
                let index = decisions.len();
                decisions.push(apply_nli(pending, scores, config, &validator));
                if decisions[index].passed() {
                    ready_at.push(index);
                }
            }
        }
    }
    dedupe(&mut decisions, &ready_at, existing, config);
    Ok(decisions)
}

#[derive(Debug, Clone)]
pub struct ExistingCard {
    pub id: String,
    pub origin: String,
    pub norm: String,
    pub all: HashSet<String>,
    pub title: HashSet<String>,
    pub body: HashSet<String>,
}

impl ExistingCard {
    pub fn from_parts(id: String, title: &str, body: &str, origin: String) -> Self {
        let title_tokens = tokens(title);
        let body_tokens = tokens(body);
        let mut all = title_tokens.clone();
        all.extend(body_tokens.iter().cloned());
        Self {
            id,
            origin,
            norm: exact_key(title, body),
            all,
            title: title_tokens,
            body: body_tokens,
        }
    }
}

fn dedupe(
    decisions: &mut [Decision],
    ready_at: &[usize],
    existing: &[ExistingCard],
    config: &Config,
) {
    let mut order = ready_at.to_vec();
    order.sort_by(|&left, &right| {
        decisions[left]
            .id
            .cmp(&decisions[right].id)
            .then(decisions[left].origin.cmp(&decisions[right].origin))
    });
    let mut norms: HashMap<String, String> = existing
        .iter()
        .map(|card| (card.norm.clone(), card.id.clone()))
        .collect();
    let mut kept = existing.to_vec();
    for index in order {
        if let Some(hit) = conflict(&decisions[index], &norms, &kept, config) {
            decisions[index].reasons.push(hit);
            decisions[index].card = None;
            decisions[index].claim_type = None;
            decisions[index].evidence = None;
            decisions[index].source_class = None;
            continue;
        }
        let decision = &decisions[index];
        norms.insert(decision.norm.clone(), decision.id.clone());
        let mut all = decision.title_tokens.clone();
        all.extend(decision.body_tokens.iter().cloned());
        kept.push(ExistingCard {
            id: decision.id.clone(),
            origin: decision.origin.clone(),
            norm: decision.norm.clone(),
            all,
            title: decision.title_tokens.clone(),
            body: decision.body_tokens.clone(),
        });
    }
}

fn conflict(
    decision: &Decision,
    norms: &HashMap<String, String>,
    kept: &[ExistingCard],
    config: &Config,
) -> Option<Reason> {
    if let Some(other) = kept.iter().find(|card| card.id == decision.id) {
        let code = if other.origin.starts_with("existing:") {
            "duplicate_existing_id"
        } else {
            "duplicate_id"
        };
        return Some(reason(code, format!("same id as {}", other.id)));
    }
    if let Some(other) = norms.get(&decision.norm) {
        return Some(reason(
            "duplicate_text",
            format!("same wording as {other}"),
        ));
    }
    let mut all = decision.title_tokens.clone();
    all.extend(decision.body_tokens.iter().cloned());
    for other in kept {
        let near = jaccard(&all, &other.all) >= config.near_jaccard
            || (jaccard(&decision.title_tokens, &other.title) >= config.title_jaccard
                && jaccard(&decision.body_tokens, &other.body) >= config.body_jaccard_with_title);
        if near {
            return Some(reason(
                "near_duplicate",
                format!("wording is close to {}", other.id),
            ));
        }
    }
    None
}

fn apply_nli(
    pending: Pending,
    scores: &[NliScore],
    config: &Config,
    validator: &jsonschema::Validator,
) -> Decision {
    let mut nli = Vec::new();
    let mut reasons = Vec::new();
    let mut notes = pending.notes.clone();
    for item in &pending.items {
        let score = &scores[item.pair_index];
        if score.truncated && !notes.iter().any(|note| note == "nli_truncated") {
            notes.push("nli_truncated".to_string());
        }
        if let Some(code) = nli_failure(score, config.min_entailment) {
            reasons.push(reason(
                code,
                format!("label {} entailment {:.4}", score.label, score.entailment),
            ));
        }
        nli.push(score.clone());
    }
    if !reasons.is_empty() {
        return blank(&pending, reasons, notes, nli);
    }
    let view_items = pending.items.iter().filter(|item| item.view).count();
    let claim_type = assign_type(&pending.draft_type, &pending.items, view_items);
    let type_cap: u8 = match claim_type.as_str() {
        "fact" => 3,
        "interpretation" | "contested" => 2,
        _ => 1,
    };
    let mut evidence_rank = 3u8;
    let mut binding_class = pending
        .items
        .first()
        .map(|item| item.class.clone())
        .unwrap_or_else(|| "other".to_string());
    for item in &pending.items {
        let score = &scores[item.pair_index];
        let mut candidate = 1u8;
        if score.entailment >= config.moderate_entailment && item.recall >= 0.5 {
            candidate = 2;
        }
        if score.entailment >= config.strong_entailment && item.recall >= config.strong_token_recall
        {
            candidate = 3;
        }
        if score.truncated {
            candidate = candidate.min(2);
        }
        let rank = candidate.min(config.ceiling_rank(&item.class)).min(type_cap);
        if rank < evidence_rank {
            evidence_rank = rank;
            binding_class = item.class.clone();
        }
    }
    if evidence_rank == 0 {
        return blank(
            &pending,
            vec![reason(
                "evidence_none",
                "the source class cannot support a sourced card",
            )],
            notes,
            nli,
        );
    }
    let evidence = rank_name(evidence_rank).to_string();
    let publish_views = view_items >= 2;
    let card = build_card(&pending, &claim_type, &evidence, publish_views);
    let mut schema_errors = Vec::new();
    for err in validator.iter_errors(&card) {
        schema_errors.push(err.to_string());
        if schema_errors.len() == 4 {
            break;
        }
    }
    if !schema_errors.is_empty() {
        return blank(
            &pending,
            vec![reason("schema_invalid", schema_errors.join("; "))],
            notes,
            nli,
        );
    }
    let body_tokens = tokens(&pending.body);
    Decision {
        origin: pending.origin,
        id: pending.id.clone(),
        reasons,
        card: Some(card),
        claim_type: Some(claim_type),
        evidence: Some(evidence),
        source_class: Some(binding_class),
        notes,
        nli,
        shard: None,
        norm: exact_key(&pending.title, &pending.body),
        title_tokens: tokens(&pending.title),
        body_tokens,
    }
}

pub fn nli_failure(score: &NliScore, min_entailment: f32) -> Option<&'static str> {
    let label = score
        .label
        .trim()
        .to_ascii_lowercase()
        .replace([' ', '_'], "-");
    if label == "entailment" && score.entailment >= min_entailment {
        None
    } else if label == "contradiction" {
        Some("nli_contradiction")
    } else {
        Some("nli_not_entailed")
    }
}

fn assign_type(draft_type: &str, items: &[Item], view_items: usize) -> String {
    if view_items >= 2 {
        return "contested".to_string();
    }
    let computed = if items.iter().any(|item| item.opinion) {
        "opinion"
    } else if items.iter().any(|item| item.interpretation) {
        "interpretation"
    } else {
        "fact"
    };
    match draft_type {
        "opinion" => "opinion".to_string(),
        "interpretation" if computed == "fact" => "interpretation".to_string(),
        _ => computed.to_string(),
    }
}

fn build_card(pending: &Pending, claim_type: &str, evidence: &str, publish_views: bool) -> Value {
    let sources: Vec<Value> = pending
        .sources
        .iter()
        .map(|source| {
            json!({
                "title": source.title,
                "url": source.url,
                "author": source.author,
                "date": source.date,
                "accessed": source.accessed,
                "note": source.note,
            })
        })
        .collect();
    let views: Vec<Value> = if publish_views {
        pending
            .views
            .iter()
            .filter_map(|view| {
                let source = pending
                    .sources
                    .iter()
                    .find(|source| source.source_id == view.source_id)?;
                Some(json!({
                    "label": view.label,
                    "summary": view.summary,
                    "status": view.status,
                    "sources": [{
                        "title": source.title,
                        "url": source.url,
                        "author": source.author,
                        "date": source.date,
                        "accessed": source.accessed,
                        "note": source.note,
                    }],
                }))
            })
            .collect()
    } else {
        Vec::new()
    };
    let mut card = json!({
        "id": pending.id,
        "title": pending.title,
        "section": pending.section,
        "category": pending.category,
        "body": pending.body,
        "claim_type": claim_type,
        "sources": sources,
        "evidence_strength": evidence,
        "said_by": pending.said_by,
        "as_of_date": pending.as_of_date,
        "status": "sourced - needs review",
        "contested_views": views,
        "related": pending.related,
    });
    if !pending.summary.is_empty() {
        card["summary"] = json!(pending.summary);
    }
    if !pending.aliases.is_empty() {
        card["aliases"] = json!(pending.aliases);
    }
    if !pending.tags.is_empty() {
        card["tags"] = json!(pending.tags);
    }
    card
}

fn blank(pending: &Pending, reasons: Vec<Reason>, notes: Vec<String>, nli: Vec<NliScore>) -> Decision {
    Decision {
        origin: pending.origin.clone(),
        id: pending.id.clone(),
        reasons,
        card: None,
        claim_type: None,
        evidence: None,
        source_class: None,
        notes,
        nli,
        shard: None,
        norm: String::new(),
        title_tokens: HashSet::new(),
        body_tokens: HashSet::new(),
    }
}

fn precheck(loaded: &LoadedDraft, config: &Config) -> Pre {
    let draft = &loaded.draft;
    let card = &draft.card;
    let mut reasons = Vec::new();
    if !id_ok(&card.id) {
        reasons.push(reason("schema_invalid", "id must be a lowercase slug"));
    }
    if card.title.trim().is_empty() || card.body.trim().is_empty() {
        reasons.push(reason("schema_invalid", "title and body are required"));
    }
    if card.section.trim().is_empty() || card.category.trim().is_empty() {
        reasons.push(reason("schema_invalid", "section and category are required"));
    }
    if !matches!(
        card.claim_type.as_str(),
        "fact" | "interpretation" | "opinion" | "contested"
    ) {
        reasons.push(reason(
            "schema_invalid",
            "claim_type must be fact, interpretation, opinion, or contested",
        ));
    }
    for field in [&card.title, &card.summary, &card.body, &card.said_by] {
        if contains_ip(field) {
            reasons.push(reason("contains_ip", "a card field contains an IP address"));
            break;
        }
    }
    for (index, source) in card.sources.iter().enumerate() {
        let host_banned = host_of(&source.url)
            .map(|host| config.host_banned(&host))
            .unwrap_or(false);
        if contains_ip(&source.url) || contains_ip(&source.note) || contains_ip(&source.author) {
            reasons.push(reason(
                "contains_ip",
                format!("card source {index} contains an IP address"),
            ));
        }
        if host_banned
            || author_is_wikipedia(&source.author)
            || title_is_wikipedia(&source.title)
            || mentions_wikipedia(&source.note)
        {
            reasons.push(reason(
                "wikipedia",
                format!("card source {index} is Wikipedia"),
            ));
        }
    }
    if draft.stored_sources.is_empty() {
        reasons.push(reason("unsourced", "unsourced - needs review"));
        return Pre::Reject(reject_now(loaded, reasons));
    }

    let mut usable: Vec<OutSource> = Vec::new();
    for stored in &draft.stored_sources {
        if vet_source(loaded, stored, config, &mut reasons) {
            let host = host_of(&stored.url).unwrap_or_default();
            usable.push(OutSource {
                source_id: stored.source_id.clone(),
                title: stored.title.trim().to_string(),
                url: stored.url.trim().to_string(),
                author: stored.author.trim().to_string(),
                date: stored.date.trim().to_string(),
                accessed: stored.accessed.trim().to_string(),
                note: format!(
                    "Licence: {}. The quoted span is in the stored source file.",
                    stored.licence.trim()
                ),
                class: config.class_of(&host),
            });
        }
    }

    if draft.claims.is_empty() && draft.views.is_empty() {
        reasons.push(reason("span_missing", "the draft has no quoted span"));
    }
    let mut items = Vec::new();
    let mut cited: Vec<String> = Vec::new();
    for (index, claim) in draft.claims.iter().enumerate() {
        if quote(
            loaded,
            config,
            &usable,
            &claim.source_id,
            &claim.text,
            &claim.span,
            claim.byte_start,
            claim.byte_end,
            &format!("claim {index}"),
            true,
            false,
            &mut reasons,
            &mut items,
        ) {
            push_unique(&mut cited, &claim.source_id);
        }
    }
    let mut views = Vec::new();
    let mut good_views = 0usize;
    for (index, view) in draft.views.iter().enumerate() {
        if view.label.trim().is_empty() || view.summary.trim().is_empty() || view.status.trim().is_empty()
        {
            reasons.push(reason(
                "schema_invalid",
                format!("view {index} needs a label, summary, and status"),
            ));
        }
        let ok = quote(
            loaded,
            config,
            &usable,
            &view.source_id,
            &view.summary,
            &view.span,
            view.byte_start,
            view.byte_end,
            &format!("view {index}"),
            false,
            true,
            &mut reasons,
            &mut items,
        );
        if ok && !view.label.trim().is_empty() && !view.summary.trim().is_empty() && !view.status.trim().is_empty()
        {
            good_views += 1;
            push_unique(&mut cited, &view.source_id);
            views.push(OutView {
                label: view.label.trim().to_string(),
                summary: view.summary.trim().to_string(),
                status: view.status.trim().to_string(),
                source_id: view.source_id.clone(),
            });
        }
    }
    if card.claim_type == "contested" && good_views < 2 {
        reasons.push(reason(
            "contested_missing_side",
            "a contested card needs two views, each with its own quoted span",
        ));
    }
    let sources: Vec<OutSource> = cited
        .iter()
        .filter_map(|id| usable.iter().find(|source| source.source_id == *id).cloned())
        .collect();
    let mut named_ids = Vec::new();
    for claim in &draft.claims {
        push_unique(&mut named_ids, &claim.source_id);
    }
    for view in &draft.views {
        push_unique(&mut named_ids, &view.source_id);
    }
    let named: Vec<OutSource> = named_ids
        .iter()
        .filter_map(|id| usable.iter().find(|source| source.source_id == *id).cloned())
        .collect();
    let attributed = if sources.is_empty() { &named } else { &sources };
    let authors: Vec<String> = attributed.iter().map(|source| source.author.clone()).collect();
    if !card.said_by.trim().is_empty() && !author_listed(&card.said_by, &authors) {
        reasons.push(reason(
            "said_by_not_in_sources",
            "said_by is not one of the source authors",
        ));
    }
    let said_by = if card.said_by.trim().is_empty() {
        join_authors(&authors)
    } else {
        card.said_by.trim().to_string()
    };
    if said_by.trim().is_empty() && !reasons.iter().any(|reason| reason.code == "author_missing") {
        reasons.push(reason("author_missing", "no author is left to name"));
    }
    let as_of_date = match resolve_as_of(&card.as_of_date, attributed) {
        Ok(date) => date,
        Err(code) => {
            reasons.push(reason(
                code,
                "as_of_date is not a source date or an accessed date",
            ));
            String::new()
        }
    };
    if !reasons.is_empty() {
        return Pre::Reject(reject_now(loaded, reasons));
    }
    let mut notes = Vec::new();
    if mentions_wikipedia(&format!("{} {}\n{}", card.title, card.summary, card.body)) {
        notes.push("mentions_wikipedia".to_string());
    }
    Pre::Ready(Pending {
        origin: loaded.origin.clone(),
        id: card.id.clone(),
        title: card.title.trim().to_string(),
        section: card.section.trim().to_string(),
        category: card.category.trim().to_string(),
        summary: card.summary.trim().to_string(),
        body: card.body.clone(),
        related: clean_strings(&card.related),
        aliases: clean_strings(&card.aliases),
        tags: clean_strings(&card.tags),
        said_by,
        as_of_date,
        draft_type: card.claim_type.clone(),
        notes,
        sources,
        views,
        items,
    })
}

fn vet_source(
    loaded: &LoadedDraft,
    stored: &StoredSource,
    config: &Config,
    reasons: &mut Vec<Reason>,
) -> bool {
    let before = reasons.len();
    let id = &stored.source_id;
    if stored.title.trim().is_empty() {
        reasons.push(reason("schema_invalid", format!("source {id} needs a title")));
    }
    if author_missing(&stored.author) {
        reasons.push(reason("author_missing", format!("source {id} has no author")));
    }
    if author_is_wikipedia(&stored.author) || title_is_wikipedia(&stored.title) {
        reasons.push(reason("wikipedia", format!("source {id} is Wikipedia")));
    }
    match licence_verdict(&stored.licence) {
        LicenceVerdict::Missing => {
            reasons.push(reason("licence_missing", format!("source {id} has no licence")));
        }
        LicenceVerdict::Rejected => reasons.push(reason(
            "licence_rejected",
            format!(
                "source {id} licence is not open ({})",
                redact_ips(stored.licence.trim())
            ),
        )),
        LicenceVerdict::Unrecognised => reasons.push(reason(
            "licence_unrecognised",
            format!(
                "source {id} licence is not a known open licence ({})",
                redact_ips(stored.licence.trim())
            ),
        )),
        LicenceVerdict::Open => {}
    }
    if mentions_wikipedia(&stored.licence) {
        reasons.push(reason(
            "wikipedia",
            format!("source {id} licence names Wikipedia"),
        ));
    }
    if !date_ok(&stored.date) {
        reasons.push(reason("date_missing", format!("source {id} needs a date")));
    }
    if !accessed_ok(&stored.accessed) {
        reasons.push(reason(
            "accessed_missing",
            format!("source {id} needs an accessed date"),
        ));
    }
    check_url(&stored.url, id, config, reasons);
    if stored.sha256.trim().is_empty() {
        reasons.push(reason(
            "source_hash_missing",
            format!("source {id} has no sha256"),
        ));
    }
    match loaded.files.get(&stored.source_id) {
        None => reasons.push(reason(
            "source_not_stored",
            format!("source {id} was not read"),
        )),
        Some(Err(code)) => reasons.push(reason(code, format!("source {id}"))),
        Some(Ok(body)) => {
            if !stored.sha256.trim().is_empty()
                && !stored.sha256.trim().eq_ignore_ascii_case(&body.sha256)
            {
                reasons.push(reason(
                    "source_hash_mismatch",
                    format!("source {id} sha256 does not match the file"),
                ));
            }
        }
    }
    reasons.len() == before
}

fn check_url(url: &str, id: &str, config: &Config, reasons: &mut Vec<Reason>) {
    let url = url.trim();
    if url.is_empty() {
        reasons.push(reason("url_missing", format!("source {id} has no url")));
        return;
    }
    if contains_ip(url) {
        reasons.push(reason(
            "contains_ip",
            format!("source {id} url contains an IP address"),
        ));
        return;
    }
    let Some(host) = host_of(url) else {
        reasons.push(reason(
            "schema_invalid",
            format!("source {id} url is not http(s)"),
        ));
        return;
    };
    if host.starts_with('[') || host.contains(':') {
        reasons.push(reason(
            "contains_ip",
            format!("source {id} url contains an IP address"),
        ));
        return;
    }
    if config.host_banned(&host) {
        reasons.push(reason("wikipedia", format!("source {id} host is Wikipedia")));
    }
    if config.host_placeholder(&host) {
        reasons.push(reason(
            "url_placeholder",
            format!("source {id} url is a placeholder"),
        ));
    }
}

fn quote(
    loaded: &LoadedDraft,
    config: &Config,
    usable: &[OutSource],
    source_id: &str,
    hypothesis: &str,
    span: &str,
    byte_start: Option<usize>,
    byte_end: Option<usize>,
    label: &str,
    in_summary: bool,
    view: bool,
    reasons: &mut Vec<Reason>,
    items: &mut Vec<Item>,
) -> bool {
    if hypothesis.trim().is_empty() || span.trim().is_empty() {
        reasons.push(reason(
            "span_missing",
            format!("{label} has no text or no span"),
        ));
        return false;
    }
    if contains_ip(hypothesis) || contains_ip(span) {
        reasons.push(reason(
            "contains_ip",
            format!("{label} contains an IP address"),
        ));
    }
    if !loaded
        .draft
        .stored_sources
        .iter()
        .any(|source| source.source_id == source_id)
    {
        reasons.push(reason(
            "source_not_stored",
            format!("{label} source_id is not in stored_sources"),
        ));
        return false;
    }
    if let Some(Ok(body)) = loaded.files.get(source_id) {
        if let Err(code) = span_in_source(&body.text, span, byte_start, byte_end) {
            reasons.push(reason(code, format!("{label} span")));
            return false;
        }
    }
    let Some(source) = usable.iter().find(|source| source.source_id == source_id) else {
        return false;
    };
    let haystack = if in_summary {
        format!("{}\n{}", loaded.draft.card.summary, loaded.draft.card.body)
    } else {
        loaded.draft.card.body.clone()
    };
    if !contains_whitespace_norm(&haystack, hypothesis) {
        let code = if view {
            "side_not_in_body"
        } else {
            "claim_not_in_body"
        };
        reasons.push(reason(code, format!("{label} text is not in the card body")));
    }
    items.push(Item {
        pair_index: 0,
        class: source.class.clone(),
        recall: token_recall(hypothesis, span),
        opinion: any_phrase(span, &config.opinion_phrases),
        interpretation: any_phrase(span, &config.interpretation_phrases),
        premise: span.to_string(),
        hypothesis: hypothesis.to_string(),
        view,
    });
    true
}

fn push_unique(ids: &mut Vec<String>, id: &str) {
    if !ids.iter().any(|have| have == id) {
        ids.push(id.to_string());
    }
}

fn join_authors(authors: &[String]) -> String {
    let mut out = Vec::new();
    for author in authors {
        let author = author.trim();
        if !author.is_empty() && !out.iter().any(|have: &String| have == author) {
            out.push(author.to_string());
        }
    }
    out.join("; ")
}

fn author_listed(said_by: &str, authors: &[String]) -> bool {
    let said = said_by.trim().to_ascii_lowercase();
    if said.is_empty() || authors.is_empty() {
        return false;
    }
    authors.iter().any(|author| {
        let author = author.trim().to_ascii_lowercase();
        !author.is_empty() && (said.contains(&author) || author.contains(&said))
    })
}

fn resolve_as_of(as_of: &str, sources: &[OutSource]) -> std::result::Result<String, &'static str> {
    let as_of = as_of.trim();
    if as_of.is_empty() {
        if let Some(source) = sources.iter().find(|source| date_ok(&source.date)) {
            return Ok(source.date.clone());
        }
        if let Some(source) = sources.iter().find(|source| accessed_ok(&source.accessed)) {
            return Ok(source.accessed.clone());
        }
        return Err("date_missing");
    }
    if !date_ok(as_of) {
        return Err("schema_invalid");
    }
    if sources
        .iter()
        .any(|source| source.date == as_of || source.accessed == as_of)
    {
        Ok(as_of.to_string())
    } else {
        Err("as_of_date_unmatched")
    }
}

fn clean_strings(values: &[String]) -> Vec<String> {
    values
        .iter()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .collect()
}

fn reject_now(loaded: &LoadedDraft, reasons: Vec<Reason>) -> Decision {
    Decision {
        origin: loaded.origin.clone(),
        id: loaded.draft.card.id.clone(),
        reasons,
        card: None,
        claim_type: None,
        evidence: None,
        source_class: None,
        notes: Vec::new(),
        nli: Vec::new(),
        shard: None,
        norm: String::new(),
        title_tokens: HashSet::new(),
        body_tokens: HashSet::new(),
    }
}

fn reason(code: &str, detail: impl Into<String>) -> Reason {
    Reason {
        code: code.to_string(),
        detail: redact_ips(&detail.into()),
    }
}
