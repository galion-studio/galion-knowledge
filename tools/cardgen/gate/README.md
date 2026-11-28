# cardgate

Truth gate for generated Knowledge V2 cards. It does not write the knowledge pack. Passed cards go to a new folder you name. Rejected drafts go to `rejects/` with a reason code.

A card passes only when all of these hold:

- The quoted span is in the stored source file. The match is exact UTF-8 after CR/LF becomes LF. A byte range, when the draft gives one, must be that span.
- The source file's sha256 is the hash on the draft. The hash is of the raw file bytes.
- The source is not Wikipedia, Wikidata, or a host listed in `gate.toml`.
- Author, date, accessed date, URL, and an open licence are present. Empty, `unknown`, `CC BY-NC`, `CC BY-ND`, `all rights reserved`, and an unrecognised licence are rejects.
- The card that would be written matches `v2/data/schema.json`.
- The NLI model says the span entails the claim. Entailment must be the unique top label, at or above `min_entailment` (0.50). Contradiction is `nli_contradiction`. Anything else is `nli_not_entailed`.
- The id and the normalised title+body are not already in the existing pack or earlier in this batch. Near-duplicate wording is a reject too.

The gate assigns `claim_type` and `evidence_strength`. It does not keep the draft's labels.

| Situation | claim_type | evidence ceiling |
| --- | --- | --- |
| Two quoted views, both entailed | `contested` | moderate |
| The span says "in my opinion", "I believe", "I think", or "in my view" | `opinion` | weak |
| The span hedges (`suggests`, `may be`, `likely`, `probably`, …) | `interpretation` | moderate |
| Otherwise | `fact` | the source class |

A fact is `strong` only when entailment is at least 0.90, at least 85% of the claim's content words are in the span, and the source class ceiling is strong (government, primary text, preprint, peer-reviewed, dataset). OpenStax is `scholarly_secondary`, so its ceiling is moderate. A host that is not in `gate.toml` is `other`, ceiling weak. Add a `[[domain]]` row to raise one. The gate never writes `evidence_strength: none`. No source at all is a reject whose detail is `unsourced - needs review`.

Passed cards use status `sourced - needs review`. The licence is copied into `sources[].note`. `said_by` is the source author when the draft left it empty. A contested card keeps both views side by side. The gate does not invent the missing side.

The NLI premise is the span. The hypothesis is the claim, or the view summary. One ONNX Runtime session scores pairs in batches (`--batch-size`, default 64) back to back. That is the GPU queue. DeBERTa-v3-xsmall is about 22M backbone parameters plus the embedding table. It will not fill an 8 GB GPU. Raising the batch size keeps the GPU busier; a utilisation percentage was not measured.

Default model: `cross-encoder/nli-deberta-v3-xsmall` (Apache-2.0 weights, MIT base). See `CREDITS.md`.

## Draft

```json
{
  "card": {
    "id": "brass-weight",
    "title": "Brass weight",
    "section": "world",
    "category": "science",
    "summary": "The laboratory scale showed 12 grams for the brass weight.",
    "body": "The laboratory scale showed 12 grams for the brass weight.",
    "claim_type": "fact",
    "sources": [],
    "related": []
  },
  "claims": [
    {
      "text": "The laboratory scale showed 12 grams for the brass weight.",
      "span": "The laboratory scale showed 12 grams for the brass weight.",
      "source_id": "s1",
      "byte_start": 0,
      "byte_end": 58
    }
  ],
  "stored_sources": [
    {
      "source_id": "s1",
      "path": "notes/scale.txt",
      "sha256": "<hex sha256 of the file bytes>",
      "title": "Laboratory note",
      "url": "https://www.nist.gov/brass",
      "author": "NIST",
      "date": "2020-01-02",
      "accessed": "2026-11-28",
      "licence": "public domain"
    }
  ],
  "views": []
}
```

`path` is relative to `--sources` and cannot contain `..`. `byte_start` and `byte_end` are optional byte offsets into the newline-normalised text. A contested draft puts each side in `views` with its own span, and both summaries must appear in `body`.

Unknown JSON fields are rejected. The published card has no span field: the schema forbids it.

## What this does not do

It does not download the URL. A draft can point at a file the model wrote. The hash only proves the quote is in that file. It does not listen on a port. It does not edit `v2/data/cards`, `v2/shards`, or `GALION_HORBM_KNOWLEDGE`.

## Laptop

WSL Ubuntu, repo at `/mnt/g/galion/work/` (or wherever this checkout is). Rust 1.100.1. The toolchain file pins that compiler. Nothing here was timed on the cloud VM.

```bash
cd /mnt/g/galion/work
bash tools/cardgen/gate/fetch-nli.sh
# exit 0: model.onnx, tokenizer.json, config.json, and libonnxruntime.so are under
# /mnt/g/galion/knowledge-gen/models/nli
# exit 1: python venv, the wheel, or the export failed. Read the last lines.

source /mnt/g/galion/knowledge-gen/models/nli/env.sh
cargo test --manifest-path tools/cardgen/gate/Cargo.toml
# exit 0: the rule tests passed. They do not load the NLI model.
# exit non-zero: a rule failed. The test name is the failure.

cargo build --release --manifest-path tools/cardgen/gate/Cargo.toml
# exit 0: the binary linked.
# exit non-zero: it did not compile.

OUT=/mnt/g/galion/knowledge-gen/gate-out
rm -rf "$OUT"
./tools/cardgen/gate/target/release/cardgate \
  --drafts /mnt/g/galion/knowledge-gen/drafts \
  --sources /mnt/g/galion/knowledge-gen/sources \
  --schema v2/data/schema.json \
  --existing v2/data/cards \
  --existing v2/shards \
  --out "$OUT" \
  --model /mnt/g/galion/knowledge-gen/models/nli \
  --batch-size 64 \
  --shard-size 100
# exit 0: gate-report.jsonl was written. Rejects are normal.
#   PASS for the checker is exit 0, shards/ holds only schema-valid cards,
#   and every reject file names a reason code.
#   A claim that is a copy of its span should be decision "pass" with
#   nli label entailment. If that row is nli_not_entailed, the export is
#   wrong and this is not a PASS.
# exit 1: the run did not finish. Do not keep shards/ from that run.
#   CUDA missing is exit 1. --cpu is not the GPU pass.
```

`nli_ms` in the first line of `gate-report.jsonl` is the measured score time for that run, in milliseconds. It is omitted when no pair reached the model. No other speed number is claimed.

`--cpu` scores without the CUDA provider. Use it only on a machine with no GPU.

## Reason codes

`invalid_json`, `schema_invalid`, `span_missing`, `span_not_verbatim`, `span_index_mismatch`, `unsourced`, `source_not_stored`, `source_escape`, `source_unreadable`, `source_hash_missing`, `source_hash_mismatch`, `wikipedia`, `author_missing`, `date_missing`, `accessed_missing`, `licence_missing`, `licence_rejected`, `licence_unrecognised`, `url_missing`, `url_placeholder`, `contains_ip`, `claim_not_in_body`, `side_not_in_body`, `said_by_not_in_sources`, `as_of_date_unmatched`, `contested_missing_side`, `nli_not_entailed`, `nli_contradiction`, `evidence_none`, `duplicate_existing_id`, `duplicate_id`, `duplicate_text`, `near_duplicate`.

## BIGGER IDEAS

- **One host table.** This gate and `v2/tools/truth-gate` each list domains. A new open host should be classified once.
- **Refetch the URL** on the laptop and hash the body against the stored file, so a draft cannot point at a file the model composed.
- **Every body sentence** should be a claim. Connective prose is how an unsupported sentence sneaks through.
- **A second verifier.** The 22M model will not fill the 4060. A larger MIT NLI model can disagree with it on cards this gate marked strong.
- **Contradiction inside the batch.** Two entailed spans that contradict each other should become one contested card. Do not invent the side that was not stored.
- **Shards stay immutable.** A correction is a new shard. The gate already refuses to overwrite a file.
