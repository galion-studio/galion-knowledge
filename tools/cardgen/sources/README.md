# Card source harvester

MIT. Copyright (c) 2026 Galion Labs. The repository licence covers this crate.

This is the topic plan and the fetcher for 4,200 Knowledge V2 cards. It does not write cards, does not call a model, and does not listen on a port. Passages go to `G:\galion\knowledge-gen\sources\` on the laptop (`/mnt/g/galion/knowledge-gen/sources/` in WSL). That tree is outside the git checkout. The tool refuses to write inside the repository.

C2 reads `sources/001.jsonl` through `sources/042.jsonl`. One JSON object per line, schema `galion-cardgen-source/1`.

| Field | Meaning |
| --- | --- |
| `status` | `ok` (1–3 passages), `miss` (no permitted passage), or `error` (transport; the next run retries it) |
| `passages[].text` | Raw source text, cut at 3,500 characters. Not a summary. |
| `passages[].url` | Page that was fetched |
| `passages[].source_title` | Title on that page |
| `passages[].author` | Empty when the record did not name one |
| `passages[].date` | Empty when the record did not name one |
| `passages[].licence` | Only an accepted licence. Never guessed. |
| `passages[].licence_url` | Empty when the record gave no URL |

A `miss` is not a card. C2 answers `I don't know.` Do not fill a claim from the topic title. The claim has to be a sentence in `text`.

Accepted licences: CC-BY, CC-BY-SA, CC0, a NTRS determination of `PUBLIC_USE_PERMITTED` or `GOV_PUBLIC_USE_PERMITTED`, and a U.S. government work (`US-PD`). CC-BY-NC, CC-BY-ND, and an unknown licence are dropped. Live OpenStax 2e books currently name CC-BY-NC-SA on the archive record, so they are not used. The plan points at editions whose archive record is CC-BY 4.0, including retired editions.

Providers, all over HTTPS, rate-limited, cached under `{root}/cache/`:

| Provider | What a passage is |
| --- | --- |
| `openstax` | One textbook section. Author is OpenStax, because the archive names no people. |
| `europepmc` | Abstracts whose `license` field is `cc by`, `cc by-sa`, or `cc0`. |
| `worldbank` | One indicator value, only when `sourceOrganization` names the World Bank and not UN, FAO, WHO, OECD, IMF, ILO, IEA, or UNESCO. |
| `ntrs` | An abstract whose copyright determination allows public use. |
| `nist` | One line of the NIST 2022 CODATA listing, plus the file header. |
| `gutendex` | An excerpt of a book whose `copyright` flag is false, after the Gutenberg start marker. |
| `aic` | Catalog fields for an Art Institute work with `is_public_domain` true. |

`plan --write` rebuilds `plan/001.jsonl` … `plan/042.jsonl` from `data/shards.json`. The plan check rejects a title that matches a card already in `v2/data/cards` after lowercasing and turning punctuation into spaces.

## Laptop

From the `galion-knowledge` checkout. Rust 1.85 or newer (1.100.1 is fine). Nothing here is a timing bench.

```bash
cd /mnt/g/galion/work/galion-knowledge
git fetch origin cursor/cards-sources
git checkout cursor/cards-sources

cargo test --manifest-path tools/cardgen/sources/Cargo.toml
cargo run --manifest-path tools/cardgen/sources/Cargo.toml -- plan

cargo run --release --manifest-path tools/cardgen/sources/Cargo.toml -- harvest \
  --root /mnt/g/galion/knowledge-gen \
  --cards v2/data/cards \
  --shard 020 \
  --limit 1

cargo run --release --manifest-path tools/cardgen/sources/Cargo.toml -- harvest \
  --root /mnt/g/galion/knowledge-gen \
  --cards v2/data/cards
```

`--shard 020 --limit 1` fetches one CODATA row. The full harvest is resumable: an `ok` or `miss` line is not fetched again. An `error` line is. Stop it and start the same command.

Exit codes:

| Code | Meaning |
| --- | --- |
| 0 | Plan is 4,200 topics in 42 shards of 100, with no title collision. Or the harvest finished and every attempted topic is `ok` or `miss`. |
| 1 | Harvest finished, and at least one topic is still `error`. Run the same command again. |
| 2 | Bad arguments, cards directory missing, or the output directory could not be created. |
| 3 | The plan is not 4,200 clean topics. |
| 4 | The output path is inside the git checkout. |

A `miss` still exits 0. That topic has no passage. Tests are `cargo test` (no network). There is no timing bench in this crate.
