#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Copyright (c) 2026 Galion Labs
#
# One laptop command: C1 sources, then C2 GPU drafts, then C3 truth gate,
# for each shard. Resume, progress, nvidia-smi samples, REPORT.md.
#
# Real stage commands (not a shared --root --shard for every binary):
#
#   cardgen-sources harvest --root ROOT --cards v2/data/cards --shard NNN
#   cardgen generate --sources ROOT/sources --out ROOT/drafts --shard NNN --spawn --slots 8
#   python3 convert.py convert ...   # bare card -> {card, claims, stored_sources, views}
#   cardgate --drafts ROOT/envelopes/NNN --sources ROOT/stored \
#     --schema v2/data/schema.json --existing v2/data/cards --existing v2/shards \
#     --out ROOT/gate/NNN --model ROOT/models/nli --batch-size 64 --shard-size 100
#
# Shard ids are 001-042, matching C1's plan. C3 writes gate/NNN/shards/*.json
# and gate/NNN/rejects/*.json. PASS needs every stage done and a pass rate
# at or above --min-pass-rate (default 0.5). Below that is WARN.
#
# This script does not listen. It does not write the live card pack.

set -euo pipefail

RUN_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
REPO=$(cd "$RUN_DIR/../../.." && pwd)
REPORT_PY="$RUN_DIR/report.py"
CONVERT_PY="$RUN_DIR/convert.py"

ROOT="${GALION_KNOWLEDGE_GEN:-/mnt/g/galion/knowledge-gen}"
FROM=1
SHARDS_N=42
TO=""
ONLY=""
FORCE=0
DRY=0
REPORT_ONLY=0
STOP_ON_FAIL=0
NO_FETCH=0
CPU=0
LIMIT=""
MIN_RATE="${CARDGEN_MIN_PASS_RATE:-0.5}"
SLOTS="${CARDGEN_SLOTS:-8}"
BATCH="${CARDGEN_BATCH_SIZE:-64}"
SHARD_SIZE="${CARDGEN_SHARD_SIZE:-100}"

usage() {
  cat <<'EOF'
usage: run.sh [--root DIR] [--from N] [--to N] [--shards N] [--shard N]
              [--limit N] [--cpu]
              [--min-pass-rate 0.5] [--slots 8] [--batch-size 64] [--shard-size 100]
              [--force] [--dry-run] [--report-only] [--stop-on-fail] [--no-fetch]

Shard ids are 001 through 042. Cards are written only under ROOT
(default /mnt/g/galion/knowledge-gen, or GALION_KNOWLEDGE_GEN).
Never writes v2/data/cards, v2/shards, or GALION_HORBM_KNOWLEDGE.

Exit codes:
  0  PASS: every selected shard finished, and the pass rate is at least the minimum
  1  FAIL: a stage failed, or a fetch script failed
  2  usage, protected path, missing stage command, or restrictive model id
  3  interrupted; a partial REPORT.md was still written when the root was safe
  4  WARN: stages finished and the pass rate is below the minimum
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --root) ROOT=${2:?--root needs a directory}; shift 2 ;;
    --from) FROM=${2:?--from needs a number}; shift 2 ;;
    --to) TO=${2:?--to needs a number}; shift 2 ;;
    --shards) SHARDS_N=${2:?--shards needs a number}; shift 2 ;;
    --shard) ONLY=${2:?--shard needs a number}; shift 2 ;;
    --limit) LIMIT=${2:?--limit needs a number}; shift 2 ;;
    --cpu) CPU=1; shift ;;
    --min-pass-rate) MIN_RATE=${2:?--min-pass-rate needs a number}; shift 2 ;;
    --slots) SLOTS=${2:?--slots needs a number}; shift 2 ;;
    --batch-size) BATCH=${2:?--batch-size needs a number}; shift 2 ;;
    --shard-size) SHARD_SIZE=${2:?--shard-size needs a number}; shift 2 ;;
    --force) FORCE=1; shift ;;
    --dry-run) DRY=1; shift ;;
    --report-only) REPORT_ONLY=1; shift ;;
    --stop-on-fail) STOP_ON_FAIL=1; shift ;;
    --no-fetch) NO_FETCH=1; shift ;;
    -h|--help) usage; exit 0 ;;
    *) echo "unknown argument: $1" >&2; usage >&2; exit 2 ;;
  esac
done

is_int() { [[ "$1" =~ ^[0-9]+$ ]]; }
is_int "$FROM" || { echo "--from must be an integer" >&2; exit 2; }
is_int "$SHARDS_N" || { echo "--shards must be an integer" >&2; exit 2; }
if [[ -n "$ONLY" ]]; then
  is_int "$ONLY" || { echo "--shard must be an integer" >&2; exit 2; }
  FROM=$((10#$ONLY))
  TO=$FROM
elif [[ -n "$TO" ]]; then
  is_int "$TO" || { echo "--to must be an integer" >&2; exit 2; }
else
  if [[ "$SHARDS_N" -lt 1 ]]; then
    echo "--shards must be at least 1" >&2
    exit 2
  fi
  TO=$((FROM + SHARDS_N - 1))
fi
if [[ "$TO" -lt "$FROM" ]]; then
  echo "--to is before --from" >&2
  exit 2
fi
if [[ "$FROM" -lt 1 ]]; then
  echo "shard ids are 001-042; --from ${FROM} is below 001" >&2
  exit 2
fi
if [[ -n "$LIMIT" ]] && ! is_int "$LIMIT"; then
  echo "--limit must be an integer" >&2
  exit 2
fi

pad() { printf '%03d' "$((10#$1))"; }

assert_root_safe() {
  local root repo cards horbm
  root=$(realpath -m "$1")
  repo=$(realpath -m "$REPO")
  cards=$(realpath -m "$REPO/v2/data/cards")
  case "$root/" in
    "$repo/"*|"$repo")
      echo "refusing root inside the git repo: $root" >&2
      exit 2
      ;;
  esac
  case "$cards/" in
    "$root/"*)
      echo "refusing root that contains the live cards: $root" >&2
      exit 2
      ;;
  esac
  if [[ -n "${GALION_HORBM_KNOWLEDGE:-}" ]]; then
    horbm=$(realpath -m "$GALION_HORBM_KNOWLEDGE")
    case "$root/" in
      "$horbm/"*|"$horbm")
        echo "refusing root inside GALION_HORBM_KNOWLEDGE" >&2
        exit 2
        ;;
    esac
  fi
  if [[ "$root" == "/" || "$root" == "/mnt" || "$root" == "/mnt/g" || "$root" == "/home" ]]; then
    echo "refusing a root that is too broad: $root" >&2
    exit 2
  fi
  ROOT=$root
}

assert_root_safe "$ROOT"

refuse_restrictive_model() {
  local id="${CARDGEN_MODEL:-}"
  local file="$REPO/tools/cardgen/gen/MODEL"
  if [[ -z "$id" && -f "$file" ]]; then
    id=$(head -n 1 "$file" || true)
  fi
  local low
  low=$(printf '%s' "$id" | tr '[:upper:]' '[:lower:]')
  case "$low" in
    *qwen2.5-3b*|*qwen-research*|*non-commercial*|*noncommercial*)
      echo "refusing restrictive weights: ${id}" >&2
      echo "Qwen2.5-3B-Instruct is Qwen Research License (non-commercial). Use an Apache-2.0 or MIT model. See CREDITS.md." >&2
      exit 2
      ;;
  esac
}

declare -a STAGE_CMD STAGE_ARGS

release_or_cargo() {
  local dir="$1" bin_name="$2"
  local built="$dir/target/release/$bin_name"
  STAGE_CMD=()
  if [[ -n "${3:-}" ]]; then
    local override="${!3-}"
    if [[ -n "$override" ]]; then
      if [[ -e "$override" ]] || command -v "$override" >/dev/null 2>&1; then
        STAGE_CMD=("$override")
        return 0
      fi
      echo "missing $3=$override" >&2
      return 2
    fi
  fi
  if [[ -x "$built" ]]; then
    STAGE_CMD=("$built")
    return 0
  fi
  if [[ -f "$dir/Cargo.toml" ]]; then
    STAGE_CMD=(cargo run --release --manifest-path "$dir/Cargo.toml" --)
    return 0
  fi
  echo "missing $bin_name in $dir" >&2
  return 2
}

prepare_stage() {
  local stage="$1" shard="$2"
  local cards="$REPO/v2/data/cards"
  local model="${CARDGEN_NLI_MODEL:-$ROOT/models/nli}"
  STAGE_ARGS=()
  case "$stage" in
    c1)
      release_or_cargo "$REPO/tools/cardgen/sources" cardgen-sources CARDGEN_C1 || return 2
      STAGE_ARGS=(harvest --root "$ROOT" --cards "$cards" --shard "$shard")
      ;;
    c2)
      release_or_cargo "$REPO/tools/cardgen/gen" cardgen CARDGEN_C2 || return 2
      STAGE_ARGS=(generate --sources "$ROOT/sources" --out "$ROOT/drafts" --shard "$shard" --spawn --slots "$SLOTS")
      if [[ -n "$LIMIT" ]]; then
        STAGE_ARGS+=(--limit "$LIMIT")
      fi
      ;;
    convert)
      STAGE_CMD=(python3 "$CONVERT_PY" convert)
      STAGE_ARGS=(--shard "$shard" --sources "$ROOT/sources/$shard.jsonl" --cards "$ROOT/drafts/$shard" --stored-root "$ROOT/stored" --out "$ROOT/envelopes/$shard" --repo "$REPO")
      ;;
    c3)
      release_or_cargo "$REPO/tools/cardgen/gate" cardgate CARDGEN_C3 || return 2
      STAGE_ARGS=(--drafts "$ROOT/envelopes/$shard" --sources "$ROOT/stored" --schema "$REPO/v2/data/schema.json" --existing "$cards" --out "$ROOT/gate/$shard" --model "$model" --batch-size "$BATCH" --shard-size "$SHARD_SIZE")
      if [[ -d "$REPO/v2/shards" ]]; then
        STAGE_ARGS+=(--existing "$REPO/v2/shards")
      fi
      if [[ "$CPU" -eq 1 ]]; then
        STAGE_ARGS+=(--cpu)
      fi
      ;;
    *)
      echo "unknown stage $stage" >&2
      return 2
      ;;
  esac
}

show_stage() {
  local part
  for part in "${STAGE_CMD[@]}" "${STAGE_ARGS[@]}"; do
    printf '%q ' "$part"
  done
  printf '\n'
}

if [[ "$DRY" -eq 1 ]]; then
  echo "root=$ROOT"
  echo "repo=$REPO"
  echo "shards=$(pad "$FROM")..$(pad "$TO")"
  echo "min_pass_rate=$MIN_RATE"
  shard=$(pad "$FROM")
  for stage in c1 c2 convert c3; do
    prepare_stage "$stage" "$shard" || exit 2
    printf '%s: ' "$stage"
    show_stage
  done
  echo "dry-run: commands resolve. This is not a card pass."
  exit 0
fi

if [[ "$REPORT_ONLY" -eq 1 ]]; then
  if [[ ! -d "$ROOT" ]]; then
    echo "report root is missing: $ROOT" >&2
    exit 2
  fi
  python3 "$REPORT_PY" write --root "$ROOT" --repo "$REPO" --from "$FROM" --to "$TO" --out "$ROOT/REPORT.md" --min-pass-rate "$MIN_RATE"
  exit $?
fi

refuse_restrictive_model

mkdir -p "$ROOT/sources" "$ROOT/drafts" "$ROOT/envelopes" "$ROOT/stored" "$ROOT/gate" \
  "$ROOT/metrics" "$ROOT/state" "$ROOT/telemetry" "$ROOT/log"

python3 - "$ROOT/state/options.json" "$LIMIT" "$CPU" <<'PY'
import json, sys
path, limit, cpu = sys.argv[1:]
body = {"c2_limit": int(limit) if limit else None, "cpu": cpu == "1"}
with open(path, "w", encoding="utf-8") as handle:
    json.dump(body, handle)
    handle.write("\n")
PY

if [[ "$CPU" -eq 1 ]]; then
  nli_env="${CARDGEN_NLI_MODEL:-$ROOT/models/nli}/env.sh"
  if [[ -f "$nli_env" ]]; then
    set -a
    set +u
    # shellcheck disable=SC1090
    source "$nli_env"
    set +a
    set -u
  fi
fi

build_cpu_llama() {
  local root="${GALION_ROOT:-/mnt/g/galion}"
  local pin="dc8e7ebf5b42dc2bd82c8614a9e63d5541332f46"
  local dest="$root/models/llama.cpp"
  local src="$root/models/llama.cpp-src"
  local build="$root/models/llama.cpp-cpu-build"
  local repo
  repo=$(realpath -m "$REPO")
  case "$(realpath -m "$dest")/" in
    "$repo/"*)
      echo "refusing to build llama-server inside the git repo" >&2
      return 2
      ;;
  esac
  if [[ -x "$dest/llama-server" && -f "$dest/VERSION" ]] && grep -q 'cpu$' "$dest/VERSION"; then
    echo "CPU llama-server already present: $dest/llama-server"
    return 0
  fi
  if ! command -v git >/dev/null 2>&1 || ! command -v cmake >/dev/null 2>&1 || ! command -v g++ >/dev/null 2>&1; then
    echo "CPU llama-server needs git, cmake, and g++" >&2
    return 2
  fi
  mkdir -p "$root/models"
  if [[ ! -d "$src/.git" ]]; then
    git clone --filter=blob:none "https://github.com/ggml-org/llama.cpp" "$src" || return $?
  fi
  git -C "$src" fetch --depth 1 origin "$pin" || return $?
  git -C "$src" checkout --detach "$pin" || return $?
  cmake -S "$src" -B "$build" -DGGML_CUDA=OFF -DLLAMA_CURL=OFF -DCMAKE_BUILD_TYPE=Release || return $?
  cmake --build "$build" --target llama-server -j "$(nproc 2>/dev/null || echo 1)" || return $?
  local real
  real=$(find "$build" -type f -name llama-server -perm -u+x -print -quit)
  if [[ -z "$real" ]]; then
    echo "CPU build finished but llama-server was not found" >&2
    return 3
  fi
  mkdir -p "$dest"
  cat > "$dest/llama-server" <<EOF
#!/bin/sh
exec $(printf '%q' "$real") "\$@"
EOF
  chmod +x "$dest/llama-server"
  printf '%s cpu\n' "$pin" > "$dest/VERSION"
  echo "ready $dest/llama-server"
}

run_fetch() {
  local dir="$REPO/tools/cardgen/gen"
  local script rc
  for script in fetch-model.sh fetch-llama.sh; do
    if [[ ! -f "$dir/$script" ]]; then
      echo "fetch: $dir/$script is not in this clone" >&2
      return 2
    fi
    echo "fetch: $script" >&2
    if [[ "$script" == "fetch-llama.sh" && "$CPU" -eq 1 ]]; then
      rc=0
      bash "$dir/$script" || rc=$?
      if [[ "$rc" -eq 0 ]]; then
        continue
      fi
      if [[ "$rc" -eq 2 ]]; then
        echo "libcudart was not found; continuing with a CPU build of llama-server (GGML_CUDA=OFF)."
        build_cpu_llama || return $?
        continue
      fi
      return "$rc"
    fi
    bash "$dir/$script" || return $?
  done
  local nli="${CARDGEN_NLI_MODEL:-$ROOT/models/nli}"
  local nli_script="$REPO/tools/cardgen/gate/fetch-nli.sh"
  if [[ -f "$nli_script" && ! -f "$nli/model.onnx" ]]; then
    echo "fetch: fetch-nli.sh" >&2
    bash "$nli_script" || return $?
  fi
}

if [[ "$NO_FETCH" -eq 0 ]]; then
  fetch_rc=0
  run_fetch || fetch_rc=$?
  if [[ "$fetch_rc" -ne 0 ]]; then
    echo "fetch failed" >&2
    exit "$fetch_rc"
  fi
else
  echo "fetch: skipped (--no-fetch)" >&2
fi
refuse_restrictive_model

export CARDGEN_ROOT="$ROOT"
export CARDGEN_REPO="$REPO"
export CARDGEN_SCHEMA="$REPO/v2/data/schema.json"
export CARDGEN_CATALOG="$REPO/v2/data/catalog.json"
export CARDGEN_EXISTING_CARDS="$REPO/v2/data/cards"
export CARDGEN_READONLY_EXISTING=1
export CARDGEN_MODEL_POLICY=permissive

cd "$REPO"

progress() {
  printf 'progress %s\n' "$*" | tee -a "$ROOT/log/progress.log" >&2
}

now_ms() {
  local t
  t=$(date +%s%3N 2>/dev/null || true)
  if [[ "$t" =~ ^[0-9]+$ ]]; then
    printf '%s\n' "$t"
  else
    printf '%s000\n' "$(date +%s)"
  fi
}

stage_status() {
  python3 "$REPORT_PY" state-get --root "$ROOT" --shard "$1" --stage "$2"
}

stage_satisfied() {
  local shard="$1" stage="$2"
  if [[ "$FORCE" -eq 1 ]]; then
    return 1
  fi
  [[ "$(stage_status "$shard" "$stage")" == "done" ]]
}

artifact_ok() {
  local shard="$1" stage="$2"
  case "$stage" in
    c1) [[ -s "$ROOT/sources/$shard.jsonl" ]] ;;
    c2) compgen -G "$ROOT/drafts/$shard/*.json" >/dev/null || [[ -s "$ROOT/drafts/$shard/misses.jsonl" ]] ;;
    convert) compgen -G "$ROOT/envelopes/$shard/*.json" >/dev/null || [[ -f "$ROOT/envelopes/$shard/.empty" ]] ;;
    c3) [[ -s "$ROOT/gate/$shard/gate-report.jsonl" || -f "$ROOT/gate/$shard/NO-DRAFTS" ]] ;;
    *) return 1 ;;
  esac
}

sample_gpu() {
  local out="$1" pid="$2"
  if ! command -v nvidia-smi >/dev/null 2>&1; then
    printf 'not measured\n' >"$out"
    return 0
  fi
  printf 'unix_ms,util_gpu,mem_used_mib,power_w\n' >"$out"
  local line ms samples=0
  while kill -0 "$pid" 2>/dev/null; do
    line=$(nvidia-smi --query-gpu=utilization.gpu,memory.used,power.draw --format=csv,noheader,nounits 2>/dev/null | head -n 1 || true)
    if [[ -z "$line" ]]; then
      if [[ "$samples" -eq 0 ]]; then
        printf 'not measured\n' >"$out"
      fi
      return 0
    fi
    ms=$(now_ms)
    printf '%s,%s\n' "$ms" "$line" >>"$out"
    samples=$((samples + 1))
    sleep 1
  done
}

kill_tree() {
  local pid="$1" child
  [[ -n "$pid" ]] || return 0
  for child in $(ps -o pid= --ppid "$pid" 2>/dev/null || true); do
    kill_tree "$child"
  done
  kill "$pid" 2>/dev/null || true
}

stage_pid=""
sampler_pid=""
prefetch_pid=""
interrupted=0

write_report() {
  python3 "$REPORT_PY" write --root "$ROOT" --repo "$REPO" --from "$FROM" --to "$TO" --out "$ROOT/REPORT.md" --min-pass-rate "$MIN_RATE" || true
}

on_stop() {
  interrupted=1
  progress "status=interrupted"
  if [[ -n "${sampler_pid}" ]]; then
    kill "$sampler_pid" 2>/dev/null || true
  fi
  if [[ -n "${stage_pid}" ]]; then
    kill_tree "$stage_pid"
  fi
  if [[ -n "${prefetch_pid}" ]]; then
    kill_tree "$prefetch_pid"
  fi
  write_report
  exit 3
}
trap on_stop INT TERM

export_shard() {
  local shard="$1"
  export CARDGEN_SHARD="$shard"
  export CARDGEN_SOURCES="$ROOT/sources/$shard.jsonl"
  export CARDGEN_DRAFTS="$ROOT/drafts/$shard"
  export CARDGEN_SHARD_DIR="$ROOT/shards/$shard"
  export CARDGEN_REJECTS="$ROOT/rejects/$shard"
  export CARDGEN_METRICS="$ROOT/metrics"
  mkdir -p "$CARDGEN_DRAFTS" "$CARDGEN_SHARD_DIR" "$CARDGEN_REJECTS"
}

clear_gate_out() {
  local shard="$1"
  local dest="$ROOT/gate/$shard"
  case "$dest" in
    "$ROOT"/gate/[0-9][0-9][0-9]) rm -rf "$dest" ;;
    *)
      echo "refusing to remove $dest" >&2
      return 2
      ;;
  esac
}

run_stage_once() {
  local stage="$1" shard="$2"
  local log="$ROOT/log/$shard-$stage.log"
  local csv="$ROOT/telemetry/$shard-$stage.csv"
  prepare_stage "$stage" "$shard" || return $?
  export_shard "$shard"
  if [[ "$stage" == "c3" ]]; then
    if ! compgen -G "$ROOT/envelopes/$shard/*.json" >/dev/null; then
      mkdir -p "$ROOT/gate/$shard"
      printf 'no drafts\n' >"$ROOT/gate/$shard/NO-DRAFTS"
      python3 "$REPORT_PY" state-set --root "$ROOT" --shard "$shard" --stage "$stage" \
        --status done --exit 0 --wall 0 --note "no drafts"
      progress "shard=$shard stage=c3 status=done exit=0 wall_s=0 note=no-drafts"
      return 0
    fi
    clear_gate_out "$shard" || return $?
  fi
  python3 "$REPORT_PY" state-set --root "$ROOT" --shard "$shard" --stage "$stage" --status running --exit -1
  local start end wall rc
  start=$(now_ms)
  rc=0
  if [[ "$stage" == "c2" || "$stage" == "c3" ]]; then
    # Log the stage directly. A pipe here would make $! the pipe, not the stage,
    # and an interrupt would leave the GPU process running.
    "${STAGE_CMD[@]}" "${STAGE_ARGS[@]}" >>"$log" 2>&1 &
    stage_pid=$!
    sample_gpu "$csv" "$stage_pid" &
    sampler_pid=$!
    wait "$stage_pid" || rc=$?
    stage_pid=""
    kill "$sampler_pid" 2>/dev/null || true
    wait "$sampler_pid" 2>/dev/null || true
    sampler_pid=""
  else
    "${STAGE_CMD[@]}" "${STAGE_ARGS[@]}" >>"$log" 2>&1 || rc=$?
  fi
  end=$(now_ms)
  wall=$(awk -v a="$start" -v b="$end" 'BEGIN{printf "%.3f", (b-a)/1000}')
  local status="failed" note=""
  if [[ "$rc" -eq 0 ]]; then
    if [[ "$stage" == "c1" ]]; then
      local lic_rc=0
      python3 "$REPORT_PY" licence --root "$ROOT" --shard "$shard" || lic_rc=$?
      if [[ "$lic_rc" -ne 0 ]]; then
        rc=$lic_rc
        note="restrictive source licence"
      fi
    fi
  fi
  if [[ "$rc" -eq 0 ]] && artifact_ok "$shard" "$stage"; then
    status="done"
  elif [[ "$rc" -eq 0 ]]; then
    status="failed"
    note="exit 0 but expected output missing"
    rc=1
  else
    status="failed"
  fi
  python3 "$REPORT_PY" state-set --root "$ROOT" --shard "$shard" --stage "$stage" \
    --status "$status" --exit "$rc" --wall "$wall" --note "$note"
  progress "shard=$shard stage=$stage status=$status exit=$rc wall_s=$wall"
  return "$rc"
}

run_stage() {
  local stage="$1" shard="$2"
  local rc=0
  run_stage_once "$stage" "$shard" || rc=$?
  if [[ "$rc" -ne 0 && "$rc" -ne 2 && "$rc" -ne 127 ]]; then
    progress "shard=$shard stage=$stage status=retry"
    run_stage_once "$stage" "$shard" || rc=$?
  fi
  return "$rc"
}

# Fail before any shard if a stage command is not on disk.
prepare_stage c1 "$(pad "$FROM")"
prepare_stage c2 "$(pad "$FROM")"
prepare_stage c3 "$(pad "$FROM")"

SHARD_LIST=()
n=$FROM
while [[ "$n" -le "$TO" ]]; do
  SHARD_LIST+=("$(pad "$n")")
  n=$((n + 1))
done
TOTAL=${#SHARD_LIST[@]}

prefetch_next() {
  local shard="$1"
  if stage_satisfied "$shard" c1 && artifact_ok "$shard" c1; then
    return 0
  fi
  (
    run_stage c1 "$shard"
  ) &
  prefetch_pid=$!
}

any_failed=0
index=0
for shard in "${SHARD_LIST[@]}"; do
  index=$((index + 1))
  if [[ -n "${prefetch_pid}" ]]; then
    wait "$prefetch_pid" || true
    prefetch_pid=""
  fi
  progress "shard=$shard n=$index/$TOTAL stage=c1 status=check"
  if stage_satisfied "$shard" c1 && artifact_ok "$shard" c1; then
    progress "shard=$shard stage=c1 status=skip"
  else
    if ! run_stage c1 "$shard"; then
      any_failed=1
      progress "shard=$shard stage=c1 status=stop-shard"
      if [[ "$STOP_ON_FAIL" -eq 1 ]]; then
        break
      fi
      continue
    fi
  fi

  next_i=$((10#$shard + 1))
  if [[ "$next_i" -le "$TO" ]]; then
    prefetch_next "$(pad "$next_i")"
  fi

  if stage_satisfied "$shard" c2 && artifact_ok "$shard" c2; then
    progress "shard=$shard stage=c2 status=skip"
  else
    if ! run_stage c2 "$shard"; then
      any_failed=1
      progress "shard=$shard stage=c2 status=stop-shard"
      if [[ "$STOP_ON_FAIL" -eq 1 ]]; then
        break
      fi
      continue
    fi
  fi

  if stage_satisfied "$shard" convert && artifact_ok "$shard" convert; then
    progress "shard=$shard stage=convert status=skip"
  else
    if ! run_stage convert "$shard"; then
      any_failed=1
      progress "shard=$shard stage=convert status=stop-shard"
      if [[ "$STOP_ON_FAIL" -eq 1 ]]; then
        break
      fi
      continue
    fi
  fi

  if stage_satisfied "$shard" c3 && artifact_ok "$shard" c3; then
    progress "shard=$shard stage=c3 status=skip"
  else
    if ! run_stage c3 "$shard"; then
      any_failed=1
      progress "shard=$shard stage=c3 status=stop-shard"
      if [[ "$STOP_ON_FAIL" -eq 1 ]]; then
        break
      fi
      continue
    fi
  fi
done

if [[ -n "${prefetch_pid}" ]]; then
  wait "$prefetch_pid" || true
  prefetch_pid=""
fi

set +e
python3 "$REPORT_PY" write --root "$ROOT" --repo "$REPO" --from "$FROM" --to "$TO" --out "$ROOT/REPORT.md" --min-pass-rate "$MIN_RATE"
report_rc=$?
set -e
progress "report=$ROOT/REPORT.md report_exit=$report_rc"
if [[ "$any_failed" -ne 0 ]]; then
  exit 1
fi
exit "$report_rc"
