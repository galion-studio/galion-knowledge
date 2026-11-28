# Card generation

One laptop command builds sourced Knowledge V2 cards into a new folder. It does not edit the cards already in this repo, and it does not write `GALION_HORBM_KNOWLEDGE`.

The work is split on purpose:

| Part | Directory | Role |
| --- | --- | --- |
| C1 | `tools/cardgen/sources/` | Topic plan and source passages. Writes `sources/NNN.jsonl`. |
| C2 | `tools/cardgen/gen/` | GPU drafts from those passages. Writes `drafts/NNN/` and `metrics/NNN-c2.json`. |
| C3 | `tools/cardgen/gate/` | Checks the quote, the licence, the schema, and entailment. Writes passed cards to `shards/NNN/` and reasons to `rejects/`. |
| C4 | `tools/cardgen/run/` | Runs C1, then C2, then C3, per shard. Resume, progress, GPU samples, report, read-only loader. |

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

## What a pass is

`bash tools/cardgen/run/run.sh` exits 0, and `/mnt/g/galion/knowledge-gen/REPORT.md` says `result: PASS`.

That means every requested shard has c1, c2, and c3 recorded as done. Passed and rejected counts are the card files and the reject records on disk. `tokens/s` is copied from `metrics/NNN-c2.json` when C2 wrote `tokens_per_sec`. GPU percent, memory, and power are reduced from `nvidia-smi` samples taken during c2 and c3. Wall time is the sum of the three stage clocks. If a figure was not written, the report says **not measured**.

`--dry-run` exiting 0 only means the three stage commands were found. It is not a card pass.

## Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Every selected shard finished c1, c2, and c3. |
| 1 | One or more shards failed, or a fetch script that C2 shipped returned non-zero. `REPORT.md` is still written. |
| 2 | Bad arguments, root is a protected path, a stage command is missing, or `CARDGEN_MODEL` names restrictive weights (Qwen2.5-3B / Qwen Research License). |
| 3 | Interrupted. The stage process is stopped. A partial `REPORT.md` is written when the root was safe. |

`node tools/cardgen/run/shards-hook.js check` exits 0 when `GALION_KNOWLEDGE_SHARDS` points at a readable folder that is not the live pack, 1 when that folder is missing, and 2 when the variable is unset or the path is protected.

`python3 tools/cardgen/run/report.py self-check` exits 0 when the report counter matches a temporary fixture, and 1 when it does not. It does not read `G:`.

## Layout

```text
/mnt/g/galion/knowledge-gen/
  sources/000.jsonl          C1 passages (text, url, licence, date, author)
  drafts/000/*.json          C2 drafts
  shards/000/*.json          C3 passed cards
  rejects/000.jsonl          C3 reasons, one JSON object per line
  metrics/000-c2.json        optional tokens_per_sec
  metrics/000-c3.json        optional passed, rejected, reasons
  telemetry/000-c2.csv       nvidia-smi samples, or the words "not measured"
  state/000.json             resume
  log/progress.log
  view/                      symlinks created by the loader, not a second copy
  REPORT.md
```

Shard ids are three digits, `000` through `041` (42 shards).

## Stage contract

Each stage is started as:

```text
<command> --root /mnt/g/galion/knowledge-gen --shard 000
```

The same paths are exported as `CARDGEN_ROOT`, `CARDGEN_SHARD`, `CARDGEN_SOURCES`, `CARDGEN_DRAFTS`, `CARDGEN_SHARD_DIR`, `CARDGEN_REJECTS`, `CARDGEN_METRICS`, `CARDGEN_SCHEMA`, `CARDGEN_CATALOG`, and `CARDGEN_EXISTING_CARDS`. The existing-cards path is the live pack and is read only. `CARDGEN_READONLY_EXISTING=1`.

Command lookup, first match:

1. `CARDGEN_C1`, `CARDGEN_C2`, or `CARDGEN_C3` if set (an executable path, or a name on `PATH`).
2. `run.sh` in that stage directory.
3. `harvest.py` / `sources.py` (C1), `generate.py` / `gen.py` (C2), `gate.py` / `check.py` (C3).
4. `Cargo.toml`, via `cargo run --release --manifest-path ... --`.
5. `main.py`.

C2 should write `metrics/NNN-c2.json` with a numeric `tokens_per_sec` when it measured one. C3 should write `metrics/NNN-c3.json` and `rejects/NNN.jsonl` objects `{"id","reason"}`. A stage that exits 0 without its output file is recorded as failed and is retried once.

If `tools/cardgen/gen/fetch.sh` or `fetch.py` exists, the runner calls it once before the shards. Weights belong on `G:`, not in git. If `CARDGEN_MODEL` or the first line of `tools/cardgen/gen/MODEL` names Qwen2.5-3B, `qwen-research`, or a non-commercial licence, the runner exits 2 and starts no shard. See [CREDITS.md](../../CREDITS.md).

After C1, a source line whose `licence` or `license` string is non-commercial or CC-BY-NC fails that shard. A JSONL that is not JSON is reported as not measured, not as a pass.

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

`check` prints the card count. `view` writes symlinks under `/mnt/g/galion/knowledge-gen/view/` and does not copy card bytes. `plan` prints a `horbm-memory` import into `/mnt/g/galion/knowledge-gen/horbm-index`.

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
# exit 0: fetch.sh finished. exit 1: it failed.
# If the file is not there yet, C2 has not shipped it; the full run below
# calls it automatically once it exists.
if [[ -f tools/cardgen/gen/fetch.sh ]]; then
  bash tools/cardgen/gen/fetch.sh
  echo "fetch exit=$?"
else
  echo "fetch: tools/cardgen/gen/fetch.sh is not in this clone yet"
fi

# test — no GPU job, no download.
bash tools/cardgen/run/run.sh --dry-run
echo "dry-run exit=$?"
# 0 = c1, c2, and c3 commands were found. 2 = one of them is missing.
python3 tools/cardgen/run/report.py self-check
echo "report self-check exit=$?"
# 0 = the counter matched the fixture. 1 = it did not.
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
# 0 = PASS (every shard c1, c2, c3 done).
# 1 = a shard failed, or the fetch script failed.
# 2 = bad arguments, protected path, missing stage, or restrictive weights.
# 3 = interrupted; partial REPORT.md when the root was safe.
```

Nothing in this runner binds a port. C2 may open `127.0.0.1` while a shard is generating, and it must exit with the shard command. Do not start or restart the live service on port 7881.

## Bigger ideas

- Promote a passed shard into HORBM as soon as C3 accepts it, using the new index from `plan`, so a fact is speakable before all 42 shards finish. Promotion into the live pack stays a separate consent step.
- Keep the C2 llama.cpp process loaded across shards. Reloading weights between shards is the idle time this runner cannot remove.
- Let a contested card be spoken as two sourced sides, with the disagreement left intact, instead of collapsing it to one sentence.
- Re-run only the shards whose source page changed. C1's cache already knows the page. The runner's resume is per stage, not per page.
