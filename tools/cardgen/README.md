# Card generation

One laptop command builds sourced Knowledge V2 cards into a new folder. It does not edit the cards already in this repo, and it does not write `GALION_HORBM_KNOWLEDGE`.

The work is split on purpose:

| Part | Directory | Role |
| --- | --- | --- |
| C1 | `tools/cardgen/sources/` | Topic plan and source passages. Writes `sources/NNN.jsonl`. |
| C2 | `tools/cardgen/gen/` | GPU drafts. Bare cards in `drafts/NNN/`, span offsets in the source note. |
| C3 | `tools/cardgen/gate/` | Checks the quote, the licence, the schema, and entailment. Writes `gate/NNN/shards/` and `gate/NNN/rejects/*.json`. |
| C4 | `tools/cardgen/run/` | Runs C1, C2, the envelope converter, then C3. Resume, progress, GPU samples, report, read-only loader. |

C1 fetches the next shard while C2 and C3 use the GPU on the current one. C2 and C3 stay one shard at a time so they do not fight over the RTX 4060.

Generated files stay on `G:\galion\knowledge-gen` (`/mnt/g/galion/knowledge-gen`). They are not committed.

## One command

From the `galion-knowledge` clone, in WSL:

```bash
bash tools/cardgen/run/run.sh
```

From Windows, same clone:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools\cardgen\run\run.ps1
```

The PowerShell file only starts that bash script inside WSL. It listens on nothing.

Useful flags:

```bash
bash tools/cardgen/run/run.sh --shard 0          # one shard, id 000
bash tools/cardgen/run/run.sh --from 0 --to 2    # first three shards
bash tools/cardgen/run/run.sh --force            # ignore resume and run the stages again
bash tools/cardgen/run/run.sh --dry-run          # print the three commands, start nothing
bash tools/cardgen/run/run.sh --report-only      # rewrite REPORT.md from files already there
```

`--root` defaults to `/mnt/g/galion/knowledge-gen`, or `GALION_KNOWLEDGE_GEN` when that is set. The script refuses a root inside this git repo, inside `v2/data/cards`, or inside `GALION_HORBM_KNOWLEDGE`.

Shard ids are `001` through `042`. That is C1's plan. `--from 0` is rejected.

```bash
bash tools/cardgen/run/run.sh --min-pass-rate 0.5 --slots 8 --batch-size 64 --shard-size 100
bash tools/cardgen/run/run.sh --shard 1 --limit 12 --cpu --no-fetch
```

## What a pass is

`bash tools/cardgen/run/run.sh` exits 0, and `/mnt/g/galion/knowledge-gen/REPORT.md` says `result: PASS`.

PASS needs both of these:

- c1, c2, convert, and c3 are done for every requested shard (no stage error, nothing still pending).
- gate passed / passages in is at least `--min-pass-rate` (default 0.5, also `CARDGEN_MIN_PASS_RATE`).

Passages in are the passage objects in `sources/NNN.jsonl` (capped by `--limit` when that was used). C2 misses stay in that denominator. The gate-only rate, passed / (passed + rejected), is a second line and does not decide PASS. Six gate passes out of six drafts is not a pass when twelve passages went in and six were C2 misses: that rate is 6/12. A finished run under the passage rate is `result: WARN` and exit 4. A stage error is `result: FAIL` and exit 1.

`--limit N` is passed only to C2 `generate`. `--cpu` passes `--cpu` to `cardgate` and sources `$ROOT/models/nli/env.sh` when that file exists. If `fetch-llama.sh` then exits 2 because `libcudart` is missing, the runner prints one line and builds llama-server with `GGML_CUDA=OFF`.

Passed cards are the JSON files under `gate/<shard>/shards/`. Rejects are `gate/<shard>/rejects/*.json`, and each reason object’s `code` is counted. `tokens/s` is the `predicted_tokens_per_s_mean` line C2 prints. GPU percent is the `nvidia-smi` samples taken during c2 and c3, or that same C2 log line when no sample was stored. Wall time is the sum of the stage clocks. If a figure was not written, the report says **not measured**.

`--dry-run` exiting 0 only means the four commands were found. It is not a card pass.

## Exit codes

| Code | Meaning |
| --- | --- |
| 0 | PASS. Every selected shard finished, and the pass rate is at least the minimum. |
| 1 | FAIL. A stage or a fetch script failed. `REPORT.md` is still written. |
| 2 | Bad arguments, root is a protected path, a stage command is missing, or `CARDGEN_MODEL` names restrictive weights (Qwen2.5-3B / Qwen Research License). |
| 3 | Interrupted. The stage process is stopped. A partial `REPORT.md` is written when the root was safe. |
| 4 | WARN. Stages finished and the pass rate is below the minimum, or nothing was judged. |

`node tools/cardgen/run/shards-hook.js check` exits 0 when `GALION_KNOWLEDGE_SHARDS` points at a readable folder that is not the live pack, 1 when that folder is missing, and 2 when the variable is unset or the path is protected.

`python3 tools/cardgen/run/report.py self-check` exits 0 when the report counter matches a temporary fixture, and 1 when it does not. It does not read `G:`.

## Layout

```text
/mnt/g/galion/knowledge-gen/
  sources/001.jsonl                 C1. Licence sits on passages[].licence
  drafts/001/*.json                 C2 bare cards. Span offsets are in sources[].note
  envelopes/001/*.json              converter output for C3
  stored/001/*.txt                  passage text the offsets index, sha256 of those bytes
  gate/001/shards/NNN/*.json        C3 passed cards
  gate/001/rejects/*.json           C3 reasons ({"reasons":[{"code":"..."}]})
  gate/001/gate-report.jsonl
  telemetry/001-c2.csv              nvidia-smi samples, or the words "not measured"
  state/001.json                    resume
  log/001-c2.log                    C2's predicted_tokens_per_s_mean line
  view/                             symlinks created by the loader
  REPORT.md
```

Shard ids are three digits, `001` through `042`.

## Stage contract

The runner calls each tool with that tool's flags. A release binary is used when `target/release/` already has it. Otherwise `cargo run --release --manifest-path <crate> --` is used. `CARDGEN_C1`, `CARDGEN_C2`, and `CARDGEN_C3` may name the binary.

```text
cardgen-sources harvest --root ROOT --cards v2/data/cards --shard 001

cardgen generate --sources ROOT/sources --out ROOT/drafts --shard 001 --spawn --slots 8

python3 tools/cardgen/run/convert.py convert \
  --shard 001 \
  --sources ROOT/sources/001.jsonl \
  --cards ROOT/drafts/001 \
  --stored-root ROOT/stored \
  --out ROOT/envelopes/001

cardgate \
  --drafts ROOT/envelopes/001 \
  --sources ROOT/stored \
  --schema v2/data/schema.json \
  --existing v2/data/cards \
  --existing v2/shards \
  --out ROOT/gate/001 \
  --model ROOT/models/nli \
  --batch-size 64 \
  --shard-size 100
```

C2 writes a bare card. The quote's UTF-8 offsets are `span=START-END` in `sources[].note`, into the passage prefix C2 hashed. `convert.py` writes that prefix to `stored/` and the `{card, claims, stored_sources, views}` file C3 requires. C3 will not start into an `--out` that already contains `shards/` or `rejects/`, so each shard gets a fresh `gate/NNN/`.

Before the shards, the runner calls `tools/cardgen/gen/fetch-model.sh` and `tools/cardgen/gen/fetch-llama.sh`. It does not look for `fetch.sh`. `fetch-nli.sh` runs when the NLI model file is not already under `ROOT/models/nli`. `--no-fetch` skips all three. `--with-cudart` is not passed. Weights stay on `G:`.

If `CARDGEN_MODEL` or the first line of `tools/cardgen/gen/MODEL` names Qwen2.5-3B, `qwen-research`, or a non-commercial licence, the runner exits 2. See [CREDITS.md](../../CREDITS.md).

After C1, a passage whose `licence` is non-commercial or CC-BY-NC fails that shard. The licence is read from `passages[]`, which is where C1 writes it. A JSONL that is not JSON is reported as not measured.

Resume skips a stage whose state is `done` and whose output file is still there. `--force` runs it again. A stage left `running` or `failed` is run again. One retry follows a non-zero exit other than 2 or 127.

Progress lines go to the terminal and to `log/progress.log`. The stage's own output is `log/NNN-c1.log`, `log/NNN-c2.log`, and `log/NNN-c3.log`, so the GPU process id stays the stage itself and an interrupt can stop it.

```text
progress shard=000 n=1/42 stage=c2 status=done exit=0 wall_s=12.345
```

## Read-only loader

The site on `127.0.0.1:3015` and HORBM keep their current packs. This hook only reads the new folder.

```bash
export GALION_KNOWLEDGE_SHARDS=/mnt/g/galion/knowledge-gen/shards
node tools/cardgen/run/shards-hook.js check
node tools/cardgen/run/shards-hook.js view
node tools/cardgen/run/shards-hook.js plan
```

`check` prints the card count. Point the variable at `/mnt/g/galion/knowledge-gen/gate` (it keeps files under a `shards` directory and skips `rejects` and `drafts`) or at one C3 `shards` directory. `view` writes symlinks under `/mnt/g/galion/knowledge-gen/view/` and does not copy card bytes. `plan` prints a `horbm-memory` import into `/mnt/g/galion/knowledge-gen/horbm-index`.

`horbm-memory import` archives every card that is not in the imported set. Pointing it at the live knowledge directory would archive the live pack. `plan` exits 2 if the index path is `GALION_HORBM_KNOWLEDGE` or anywhere inside this repo. Run the printed command only after `view`.

The site can read the same env by requiring the module. This change does not edit the site, so the page keeps serving the existing pack until that require is added:

```javascript
const { load } = require("../../../tools/cardgen/run/shards-hook");
const generated = load();
```

`load()` returns `{ shard, file, card }` for each passed card. It throws if the env path is inside the live pack.

`GALION_CARDGEN_SHARDS` is accepted as an alias of `GALION_KNOWLEDGE_SHARDS`. `GALION_CARDGEN_INDEX` overrides the new HORBM index directory.

## Laptop commands

Set `REPO` to the `galion-knowledge` clone. The voice tree at `/mnt/g/galion/work` is a different repository.

```bash
REPO=/mnt/g/galion/knowledge
cd "$REPO"

# fetch — weights onto G:, never into git.
# The full run calls these too, unless you pass --no-fetch.
bash tools/cardgen/gen/fetch-model.sh
echo "fetch-model exit=$?"
# 0 = the GGUF is in place and the sha256 matched.
# 1 = bad quant, or the destination is inside the repo or the live pack.
# 2 = download failed, or curl/sha256sum is missing.
# 3 = sha256 mismatch.
bash tools/cardgen/gen/fetch-llama.sh
echo "fetch-llama exit=$?"
# 0 = llama-server is ready.
# 1 = bad argument or a refused destination.
# 2 = download or build failed, or libcudart is missing (the message names --with-cudart).
# 3 = sha256 mismatch, or the build had no llama-server.
# Do not pass --with-cudart unless libcudart is absent. That download is the NVIDIA runtime.

# test — no GPU job, no download.
bash tools/cardgen/run/run.sh --dry-run
echo "dry-run exit=$?"
# 0 = c1, c2, convert, and c3 commands were found. 2 = one of them is missing.
python3 tools/cardgen/run/report.py self-check
echo "report self-check exit=$?"
# 0 = the counter matched the fixture (a 1-of-10 pass is WARN, not PASS). 1 = it did not.
python3 tools/cardgen/run/convert.py self-check
echo "convert self-check exit=$?"
# 0 = the envelope sha256 and span offsets matched the stored file. 1 = they did not.
export GALION_KNOWLEDGE_SHARDS=/mnt/g/galion/knowledge-gen/shards
node tools/cardgen/run/shards-hook.js check
echo "loader exit=$?"
# 0 = the folder is safe and readable. 1 = the folder is not there yet.
# 2 = the variable is unset or the path is the live pack.

# run — this is the measurement. tokens/s, GPU util, and wall time are written
# to /mnt/g/galion/knowledge-gen/REPORT.md. They are not measured until this
# command has run on the laptop.
bash tools/cardgen/run/run.sh
echo "run exit=$?"
# 0 = PASS (every stage done, gate passed / passages in >= 50%).
# 1 = FAIL (a stage or a fetch script failed).
# 2 = bad arguments, protected path, missing stage, or restrictive weights.
# 3 = interrupted; partial REPORT.md when the root was safe.
# 4 = WARN (stages finished, passage rate below 50%, or no passage went in).
# A CPU shard, no CUDA runtime:
#   bash tools/cardgen/run/run.sh --shard 1 --limit 12 --cpu
```

Nothing in this runner binds a port. C2 may open `127.0.0.1` while a shard is generating, and it must exit with the shard command. Do not start or restart the live service on port 7881.

## Bigger ideas

- Promote a passed shard into HORBM as soon as C3 accepts it, using the new index from `plan`, so a fact is speakable before all 42 shards finish. Promotion into the live pack stays a separate consent step.
- Keep the C2 llama.cpp process loaded across shards. Reloading weights between shards is the idle time this runner cannot remove.
- Let a contested card be spoken as two sourced sides, with the disagreement left intact, instead of collapsing it to one sentence.
- Re-run only the shards whose source page changed. C1's cache already knows the page. The runner's resume is per stage, not per page.
