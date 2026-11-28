// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Galion Labs

use std::collections::BTreeMap;
use std::path::PathBuf;

use cardgate::{
    finish_work, nli_failure, output_protected, prepare_work, resolve_under, run,
    source_text_from_bytes, Config, Decision, ExistingCard, LoadedDraft, NliScore, RunPaths,
    SourceBody,
};

fn entail(truncated: bool) -> NliScore {
    NliScore {
        label: "entailment".into(),
        entailment: 0.96,
        contradiction: Some(0.02),
        neutral: Some(0.02),
        not_entailment: None,
        truncated,
    }
}

fn neutral() -> NliScore {
    NliScore {
        label: "neutral".into(),
        entailment: 0.10,
        contradiction: Some(0.10),
        neutral: Some(0.80),
        not_entailment: None,
        truncated: false,
    }
}

fn contradict() -> NliScore {
    NliScore {
        label: "contradiction".into(),
        entailment: 0.05,
        contradiction: Some(0.90),
        neutral: Some(0.05),
        not_entailment: None,
        truncated: false,
    }
}

fn schema() -> serde_json::Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../v2/data/schema.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("{} ({err})", path.display()));
    serde_json::from_str(&text).unwrap()
}

fn config() -> Config {
    Config::embedded().unwrap()
}

fn source_body(text: &str) -> (String, SourceBody) {
    let bytes = text.as_bytes();
    let (sha256, normalized) = source_text_from_bytes(bytes).unwrap();
    (sha256.clone(), SourceBody { sha256, text: normalized })
}

fn loaded(origin: &str, json: &str, files: Vec<(&str, SourceBody)>) -> LoadedDraft {
    let draft = serde_json::from_str(json).unwrap_or_else(|err| panic!("{origin}: {err}"));
    let files = files
        .into_iter()
        .map(|(id, body)| (id.to_string(), Ok(body)))
        .collect::<BTreeMap<_, _>>();
    LoadedDraft {
        origin: origin.to_string(),
        draft,
        files,
    }
}

fn decide(drafts: &[LoadedDraft], existing: &[ExistingCard], scores: Vec<NliScore>) -> Vec<Decision> {
    let config = config();
    let work = prepare_work(drafts, &config);
    assert_eq!(work.pairs.len(), scores.len(), "pair count");
    finish_work(work, &scores, existing, &schema(), &config).unwrap()
}

fn gov_draft(id: &str, sentence: &str) -> (LoadedDraft, String) {
    let (hash, body) = source_body(sentence);
    let json = format!(
        r#"{{
          "card": {{
            "id": "{id}",
            "title": "Brass weight",
            "section": "world",
            "category": "science",
            "summary": "{sentence}",
            "body": "{sentence}",
            "claim_type": "fact",
            "said_by": "",
            "as_of_date": "",
            "sources": [],
            "related": []
          }},
          "claims": [{{
            "text": "{sentence}",
            "span": "{sentence}",
            "source_id": "s1"
          }}],
          "stored_sources": [{{
            "source_id": "s1",
            "path": "scale.txt",
            "sha256": "{hash}",
            "title": "Laboratory note",
            "url": "https://www.nist.gov/brass",
            "author": "NIST",
            "date": "2020-01-02",
            "accessed": "2026-11-28",
            "licence": "public domain"
          }}]
        }}"#
    );
    (loaded(id, &json, vec![("s1", body)]), hash)
}

#[test]
fn identical_span_on_a_government_page_is_a_strong_fact() {
    let sentence = "The laboratory scale showed 12 grams for the brass weight.";
    let (draft, _) = gov_draft("brass-weight", sentence);
    let decision = &decide(&[draft], &[], vec![entail(false)])[0];
    assert!(decision.passed(), "{:?}", decision.codes());
    assert_eq!(decision.claim_type.as_deref(), Some("fact"));
    assert_eq!(decision.evidence.as_deref(), Some("strong"));
    assert_eq!(decision.source_class.as_deref(), Some("official"));
    let card = decision.card.as_ref().unwrap();
    assert_eq!(card["status"], "sourced - needs review");
    assert!(card["sources"][0]["note"]
        .as_str()
        .unwrap()
        .contains("public domain"));
    assert_eq!(card["said_by"], "NIST");
    assert_eq!(card["as_of_date"], "2020-01-02");
}

#[test]
fn openstax_ceiling_is_moderate() {
    let sentence = "Salty taste is the perception of sodium ions.";
    let (hash, body) = source_body(sentence);
    let json = format!(
        r#"{{
          "card": {{
            "id": "salty-taste",
            "title": "Salty taste",
            "section": "world",
            "category": "medicine",
            "body": "{sentence}",
            "claim_type": "fact"
          }},
          "claims": [{{"text": "{sentence}", "span": "{sentence}", "source_id": "s1"}}],
          "stored_sources": [{{
            "source_id": "s1", "path": "taste.txt", "sha256": "{hash}",
            "title": "14.1 Sensory Perception",
            "url": "https://openstax.org/books/anatomy/pages/14-1",
            "author": "OpenStax", "date": "2022", "accessed": "2026-11-28",
            "licence": "CC BY 4.0"
          }}]
        }}"#
    );
    let decision = &decide(&[loaded("t", &json, vec![("s1", body)])], &[], vec![entail(false)])[0];
    assert!(decision.passed(), "{:?}", decision.codes());
    assert_eq!(decision.evidence.as_deref(), Some("moderate"));
    assert_eq!(decision.source_class.as_deref(), Some("scholarly_secondary"));
}

#[test]
fn hedged_span_is_interpretation_and_not_strong() {
    let sentence = "The reading suggests the bridge moved two millimeters.";
    let (draft, _) = gov_draft("bridge-move", sentence);
    let decision = &decide(&[draft], &[], vec![entail(false)])[0];
    assert!(decision.passed(), "{:?}", decision.codes());
    assert_eq!(decision.claim_type.as_deref(), Some("interpretation"));
    assert_eq!(decision.evidence.as_deref(), Some("moderate"));
}

#[test]
fn opinion_span_caps_evidence_at_weak() {
    let sentence = "In my opinion the bridge should be painted blue.";
    let (draft, _) = gov_draft("bridge-paint", sentence);
    let decision = &decide(&[draft], &[], vec![entail(false)])[0];
    assert!(decision.passed(), "{:?}", decision.codes());
    assert_eq!(decision.claim_type.as_deref(), Some("opinion"));
    assert_eq!(decision.evidence.as_deref(), Some("weak"));
}

#[test]
fn suggestion_word_is_not_the_word_suggest() {
    let sentence = "A suggestion was filed with the clerk.";
    let (draft, _) = gov_draft("suggestion-filed", sentence);
    let decision = &decide(&[draft], &[], vec![entail(false)])[0];
    assert!(decision.passed(), "{:?}", decision.codes());
    assert_eq!(decision.claim_type.as_deref(), Some("fact"));
}

#[test]
fn neutral_and_contradiction_reject() {
    let sentence = "The laboratory scale showed 12 grams for the brass weight.";
    let (left, _) = gov_draft("neutral-card", sentence);
    let (right, _) = gov_draft("contra-card", sentence);
    let decisions = decide(&[left, right], &[], vec![neutral(), contradict()]);
    assert!(decisions[0].codes().contains(&"nli_not_entailed"));
    assert!(decisions[1].codes().contains(&"nli_contradiction"));
    assert!(decisions.iter().all(|decision| !decision.passed()));
}

#[test]
fn span_missing_from_the_file_rejects() {
    let (hash, body) = source_body("The file says something else entirely.");
    let json = format!(
        r#"{{
          "card": {{
            "id": "missing-span", "title": "Missing", "section": "world", "category": "science",
            "body": "The quoted line is not here.", "claim_type": "fact"
          }},
          "claims": [{{
            "text": "The quoted line is not here.",
            "span": "The quoted line is not here.",
            "source_id": "s1"
          }}],
          "stored_sources": [{{
            "source_id": "s1", "path": "a.txt", "sha256": "{hash}",
            "title": "Note", "url": "https://www.nist.gov/a", "author": "NIST",
            "date": "2020", "accessed": "2026-11-28", "licence": "public domain"
          }}]
        }}"#
    );
    let decision = &decide(&[loaded("m", &json, vec![("s1", body)])], &[], vec![])[0];
    assert!(decision.codes().contains(&"span_not_verbatim"));
    assert!(decision.nli.is_empty());
}

#[test]
fn wikipedia_nc_licence_missing_author_and_bad_hash_reject() {
    let (hash, body) = source_body("A sentence that is present.");
    let json = format!(
        r#"{{
          "card": {{
            "id": "bad-source", "title": "Bad", "section": "world", "category": "science",
            "body": "A sentence that is present.", "claim_type": "fact"
          }},
          "claims": [{{
            "text": "A sentence that is present.",
            "span": "A sentence that is present.",
            "source_id": "s1"
          }}],
          "stored_sources": [{{
            "source_id": "s1", "path": "a.txt", "sha256": "deadbeef",
            "title": "Wikipedia", "url": "https://en.wikipedia.org/wiki/Salt",
            "author": "Wikipedia contributors", "date": "", "accessed": "2026-11-28",
            "licence": "CC BY-NC 4.0"
          }}]
        }}"#
    );
    let _ = (hash, body.clone());
    let decision = &decide(&[loaded("b", &json, vec![("s1", body)])], &[], vec![])[0];
    let codes = decision.codes();
    assert!(codes.contains(&"wikipedia"), "{codes:?}");
    assert!(codes.contains(&"licence_rejected"), "{codes:?}");
    assert!(codes.contains(&"date_missing"), "{codes:?}");
    assert!(codes.contains(&"source_hash_mismatch"), "{codes:?}");
    let blob = serde_json::to_string(&decision.reasons).unwrap();
    assert!(!blob.contains("wikipedia.org"));
}

#[test]
fn ip_address_is_rejected_and_not_copied() {
    let sentence = "The note is short.";
    let (hash, body) = source_body(sentence);
    let json = format!(
        r#"{{
          "card": {{
            "id": "has-ip", "title": "IP", "section": "world", "category": "science",
            "body": "{sentence}", "claim_type": "fact"
          }},
          "claims": [{{"text": "{sentence}", "span": "{sentence}", "source_id": "s1"}}],
          "stored_sources": [{{
            "source_id": "s1", "path": "a.txt", "sha256": "{hash}",
            "title": "Note", "url": "http://10.1.2.3/a", "author": "NIST",
            "date": "2020", "accessed": "2026-11-28", "licence": "public domain"
          }}]
        }}"#
    );
    let decision = &decide(&[loaded("ip", &json, vec![("s1", body)])], &[], vec![])[0];
    assert!(decision.codes().contains(&"contains_ip"));
    let blob = serde_json::to_string(&decision.reasons).unwrap();
    assert!(!blob.contains("10.1.2.3"));
}

#[test]
fn unsourced_uses_the_review_status() {
    let json = r#"{
      "card": {
        "id": "no-source", "title": "Empty", "section": "world", "category": "science",
        "body": "Nothing is cited.", "claim_type": "fact"
      }
    }"#;
    let decision = &decide(&[loaded("u", json, vec![])], &[], vec![])[0];
    assert!(decision.codes().contains(&"unsourced"));
    assert!(decision.reasons.iter().any(|reason| reason.detail.contains("unsourced - needs review")));
}

#[test]
fn contested_needs_two_quoted_sides() {
    let left = "The city record lists the bridge as opening in 1901.";
    let right = "The county record lists the bridge as opening in 1904.";
    let (hash_l, body_l) = source_body(left);
    let (hash_r, body_r) = source_body(right);
    let one = format!(
        r#"{{
          "card": {{
            "id": "one-side", "title": "Bridge year", "section": "world", "category": "history",
            "body": "{left}", "claim_type": "contested"
          }},
          "views": [{{
            "label": "City", "summary": "{left}", "status": "sourced",
            "source_id": "city", "span": "{left}"
          }}],
          "stored_sources": [{{
            "source_id": "city", "path": "city.txt", "sha256": "{hash_l}",
            "title": "City record", "url": "https://www.nist.gov/city",
            "author": "City clerk", "date": "1901", "accessed": "2026-11-28",
            "licence": "public domain"
          }}]
        }}"#
    );
    let two = format!(
        r#"{{
          "card": {{
            "id": "two-sides", "title": "Bridge year", "section": "world", "category": "history",
            "body": "{left}\n\n{right}", "claim_type": "fact"
          }},
          "views": [
            {{"label": "City", "summary": "{left}", "status": "sourced", "source_id": "city", "span": "{left}"}},
            {{"label": "County", "summary": "{right}", "status": "sourced", "source_id": "county", "span": "{right}"}}
          ],
          "stored_sources": [
            {{
              "source_id": "city", "path": "city.txt", "sha256": "{hash_l}",
              "title": "City record", "url": "https://www.nist.gov/city",
              "author": "City clerk", "date": "1901", "accessed": "2026-11-28",
              "licence": "public domain"
            }},
            {{
              "source_id": "county", "path": "county.txt", "sha256": "{hash_r}",
              "title": "County record", "url": "https://www.loc.gov/county",
              "author": "County clerk", "date": "1904", "accessed": "2026-11-28",
              "licence": "public domain"
            }}
          ]
        }}"#
    );
    let decisions = decide(
        &[
            loaded("one", &one, vec![("city", body_l.clone())]),
            loaded(
                "two",
                &two,
                vec![("city", body_l), ("county", body_r)],
            ),
        ],
        &[],
        vec![entail(false), entail(false)],
    );
    assert!(decisions[0].codes().contains(&"contested_missing_side"));
    assert!(decisions[1].passed(), "{:?}", decisions[1].codes());
    assert_eq!(decisions[1].claim_type.as_deref(), Some("contested"));
    assert_eq!(decisions[1].evidence.as_deref(), Some("moderate"));
    assert_eq!(decisions[1].card.as_ref().unwrap()["contested_views"].as_array().unwrap().len(), 2);
}

#[test]
fn dedupes_against_existing_cards_and_the_batch() {
    let sentence = "The laboratory scale showed 12 grams for the brass weight.";
    let (first, _) = gov_draft("aaa-card", sentence);
    let (second, _) = gov_draft("zzz-card", sentence);
    let existing = vec![ExistingCard::from_parts(
        "brass-weight".into(),
        "Brass weight",
        sentence,
        "existing:v2/data/cards/world/brass.json".into(),
    )];
    let decisions = decide(&[first, second], &existing, vec![entail(false), entail(false)]);
    assert!(decisions[0].codes().contains(&"duplicate_text") || decisions[1].codes().contains(&"duplicate_text"));
    assert_eq!(decisions.iter().filter(|decision| decision.passed()).count(), 0);

    let (fresh, _) = gov_draft("fresh-card", sentence);
    let (copy, _) = gov_draft("aaa-copy", sentence);
    let decisions = decide(&[fresh, copy], &[], vec![entail(false), entail(false)]);
    let winner = decisions.iter().find(|decision| decision.passed()).unwrap();
    assert_eq!(winner.id, "aaa-copy");
    assert!(decisions.iter().any(|decision| decision.codes().contains(&"duplicate_text")));
}

#[test]
fn duplicate_existing_id_uses_that_code() {
    let sentence = "A different sentence about a different scale.";
    let (draft, _) = gov_draft("brass-weight", sentence);
    let existing = vec![ExistingCard::from_parts(
        "brass-weight".into(),
        "Other title",
        "Other body about rivers and maps and towns.",
        "existing:pack/brass-weight.json".into(),
    )];
    let decision = &decide(&[draft], &existing, vec![entail(false)])[0];
    assert!(decision.codes().contains(&"duplicate_existing_id"));
}

#[test]
fn byte_index_must_match_the_span() {
    let sentence = "Alpha line. Beta line.";
    let (hash, body) = source_body(sentence);
    let json = format!(
        r#"{{
          "card": {{
            "id": "indexed", "title": "Indexed", "section": "world", "category": "science",
            "body": "Beta line.", "claim_type": "fact"
          }},
          "claims": [{{
            "text": "Beta line.", "span": "Beta line.", "source_id": "s1",
            "byte_start": 0, "byte_end": 5
          }}],
          "stored_sources": [{{
            "source_id": "s1", "path": "a.txt", "sha256": "{hash}",
            "title": "Note", "url": "https://www.nist.gov/a", "author": "NIST",
            "date": "2020", "accessed": "2026-11-28", "licence": "public domain"
          }}]
        }}"#
    );
    let decision = &decide(&[loaded("i", &json, vec![("s1", body)])], &[], vec![])[0];
    assert!(decision.codes().contains(&"span_index_mismatch"));
}

#[test]
fn nli_label_rules() {
    assert_eq!(nli_failure(&entail(false), 0.5), None);
    let mut low = entail(false);
    low.entailment = 0.4;
    assert_eq!(nli_failure(&low, 0.5), Some("nli_not_entailed"));
    assert_eq!(nli_failure(&contradict(), 0.5), Some("nli_contradiction"));
    assert_eq!(nli_failure(&neutral(), 0.5), Some("nli_not_entailed"));
    let tie = NliScore {
        label: "tie".into(),
        entailment: 0.5,
        contradiction: Some(0.5),
        neutral: Some(0.0),
        not_entailment: None,
        truncated: false,
    };
    assert_eq!(nli_failure(&tie, 0.5), Some("nli_not_entailed"));
}

#[test]
fn refuses_the_knowledge_tree_and_parent_paths() {
    assert!(output_protected(
        std::path::Path::new("/repo/v2/data/cards/new"),
        &[PathBuf::from("/repo/v2")]
    ));
    assert!(!output_protected(
        std::path::Path::new("/mnt/g/galion/knowledge-gen/gate-out"),
        &[PathBuf::from("/repo/v2")]
    ));
    assert_eq!(
        resolve_under(std::path::Path::new("/tmp/sources"), "../secret.txt"),
        Err("source_escape")
    );
}

#[test]
fn deterministic_run_writes_rejects_without_a_model() {
    let root = std::env::temp_dir().join(format!("cardgate-rules-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("drafts")).unwrap();
    std::fs::create_dir_all(root.join("sources")).unwrap();
    std::fs::write(root.join("sources").join("a.txt"), "The file says something else entirely.\n").unwrap();
    let sentence = "The file says something else entirely.";
    let (hash, _) = source_body(&format!("{sentence}\n"));
    let draft = format!(
        r#"{{
          "card": {{
            "id": "not-in-file", "title": "Missing", "section": "world", "category": "science",
            "body": "This span is absent.", "claim_type": "fact"
          }},
          "claims": [{{
            "text": "This span is absent.", "span": "This span is absent.", "source_id": "s1"
          }}],
          "stored_sources": [{{
            "source_id": "s1", "path": "a.txt", "sha256": "{hash}",
            "title": "Note", "url": "https://www.nist.gov/a", "author": "NIST",
            "date": "2020", "accessed": "2026-11-28", "licence": "public domain"
          }}]
        }}"#
    );
    std::fs::write(root.join("drafts").join("not-in-file.json"), draft).unwrap();
    let schema_path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../v2/data/schema.json");
    let summary = run(&RunPaths {
        drafts: root.join("drafts"),
        sources: root.join("sources"),
        schema: schema_path,
        out: root.join("out"),
        existing: Vec::new(),
        protect: Vec::new(),
        config: config(),
        shard_size: 100,
        batch_size: 8,
        model_dir: None,
        ort_dylib: None,
        cpu: true,
    })
    .unwrap();
    assert_eq!(summary.passed, 0);
    assert_eq!(summary.rejected, 1);
    assert_eq!(summary.nli_pairs, 0);
    assert!(summary.nli_ms.is_none());
    let reject = std::fs::read_to_string(root.join("out/rejects/0000-not-in-file.json")).unwrap();
    assert!(reject.contains("span_not_verbatim"));
    assert!(!root.join("out/shards").exists() || std::fs::read_dir(root.join("out/shards")).unwrap().next().is_none());
    let _ = std::fs::remove_dir_all(&root);
}
