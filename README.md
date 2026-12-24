# Galion Knowledge

Galion Knowledge is a local-first, offline static knowledge pack. A card names its source, its date, and who said it. If the pack does not know, it stays unknown.

Developed by Galion Labs. MIT License. Copyright (c) 2024–2026 Galion Labs.

## 2-Minute Quickstart

This path uses a GitHub Release archive. It needs Python 3. It does not need Node.js, Rust, or a network after the download.

1. Open the [latest GitHub Release](https://github.com/galion-studio/galion-knowledge/releases) and download `galion-knowledge-<version>.tar.gz` (or the `.zip`) and `SHA256SUMS`.
2. Verify the archive:

```bash
sha256sum -c SHA256SUMS
```

On macOS, `shasum -a 256 -c SHA256SUMS` does the same check.

3. Unpack and start the local server:

```bash
tar -xzf galion-knowledge-<version>.tar.gz
cd galion-knowledge-<version>
python3 serve.py
```

On Windows, unpack the `.zip` and double-click `start-windows.bat`. That launcher runs `py -3 serve.py`, or `python serve.py` if `py` is absent, and opens the same loopback URL.

4. Open [http://127.0.0.1:3015](http://127.0.0.1:3015). Open a card. The page shows the claim, the source, the date, and the speaker. A missing card returns 404. Unknown stays unknown.

`serve.py` uses only the Python standard library. It binds `127.0.0.1` only. Stop it with Ctrl+C.

Optional flags: `python3 serve.py --port 3015 --dir _site`.

## Build from source

Needs Node.js and npm. From the repository root:

```bash
cd v2 && npm install && npm run build && python3 serve.py
```

Output is `v2/_site/`. The same server then serves that folder at [http://127.0.0.1:3015](http://127.0.0.1:3015). `npm run dev` is a separate Eleventy preview on port 3016, also on loopback.

To pack a release archive after a successful build:

```bash
bash v2/tools/package-release.sh
```

The version defaults from `v2/package.json`. Pass a version to override it, for example `bash v2/tools/package-release.sh v2.0.0`. Artifacts land in `dist/`.

## Truth gate

The truth gate checks cards before they are published. The default run stays offline. From the repository root, with Rust 1.85 or newer:

```bash
cargo run --manifest-path v2/tools/truth-gate/Cargo.toml -- \
  --cards v2/data/cards \
  --schema v2/data/schema.json \
  --catalog v2/data/catalog.json \
  --config v2/tools/truth-gate/truth-gate.toml \
  --json v2/docs/truth-gate-report.json \
  --markdown v2/docs/truth-gate-report.md
```

It exits 0 when there is no hard failure. Warnings stay in the report. `--check-urls` requests each source URL; leave it off when the run must stay offline.

## What good looks like

- One archive, one command, one loopback URL.
- A card shows the claim, the source, the date, and the speaker.
- Evidence is weighed (`none`, `weak`, `moderate`, `strong`). Disputed views stay side by side.
- A card with no source says so. It is not ready to be repeated as fact.
- A path that is not in the pack returns 404.

## What Galion Knowledge does NOT do

- It is an offline static knowledge pack. It is not a large language model, and it does not generate answers.
- Unknown stays unknown. The pack does not invent a citation, a date, or a speaker.
- It sends no telemetry.
- The bundled server listens on `127.0.0.1` only. Nothing listens until you start it.
- The V1 Next.js app in `src/` is legacy and is not used.

## Knowledge rules

A claim names its source, its date, and who said it. `claim_type` is `fact`, `interpretation`, `opinion`, or `contested`. Cards carried over from V1 with no source use status `unsourced - needs review` and `"sources": []`. V1 truth scores are not evidence.

The card contract is [v2/data/SCHEMA.md](v2/data/SCHEMA.md) and [v2/data/schema.json](v2/data/schema.json). `npm run build` checks every card against it. Before a card is published it also has to pass the truth gate, [v2/tools/truth-gate](v2/tools/truth-gate). The gate's report and the remaining warnings are in [v2/docs/TRUTH_GATE.md](v2/docs/TRUTH_GATE.md). How a card is challenged and updated is [v2/docs/REVIEW_POLICY.md](v2/docs/REVIEW_POLICY.md).

## Where cards go

This site does not author the packs.

| Path | What it is |
| --- | --- |
| `v2/data/cards/world/*.json` | World Knowledge cards |
| `v2/data/cards/horbm/*.json` | HORBM Internal cards |
| `v2/data/cards/diary/*.json` | Diary cards, if that pack adds any |
| `v2/data/catalog.json` | Section and category names, colours, and icons. Owned by this site. |
| `v2/memory/` and `v2/docs/MEMORY_STACK.md` | Diary, memory stack, and the FTS5 export. Not built here. |
| `v2/shards/` | Add-on shards. Optional deeper packs. The catalog is [v2/docs/SHARDS.md](v2/docs/SHARDS.md). |

## How the site is built

V2 is the Base World Knowledge Pack. It is memory for HORBM, Galion’s retrieval brain, and for Galion Research. HORBM retrieves cards. It is not a large language model.

The page is built with [Eleventy](https://www.11ty.dev/) 3. The built site is static HTML, CSS, and the vendored orb. Nothing from Next.js runs with it.

The orb is the V1 scene from `src/components/KnowledgeGlobe.tsx`, ported to vanilla JavaScript on Three.js 0.161. The library files are vendored under `v2/src/assets/vendor/` (MIT). Icons are Lucide 0.378 (ISC).

The two-way HORBM diagram is [`v2/src/horbm/interactive/horbm.json`](v2/src/horbm/interactive/horbm.json). The page is `/horbm/interactive/`. How to update it, validate it, and regenerate the PNG is [v2/src/horbm/interactive/README.md](v2/src/horbm/interactive/README.md).

Links from the page: [the GitHub repo](https://github.com/galion-studio/galion-knowledge), [galion.app](https://galion.app), and [Galion Research](https://galion.app/research). Each card links the sources it actually has.

Open projects used here are listed in [CREDITS.md](CREDITS.md).
