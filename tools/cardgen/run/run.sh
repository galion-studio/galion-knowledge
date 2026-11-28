#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Copyright (c) 2026 Galion Labs
#
# One laptop command: C1 sources, then C2 GPU drafts, then C3 truth gate,
# for each shard. Resume, progress, nvidia-smi samples, REPORT.md.
#
# Stage contract (C1 tools/cardgen/sources, C2 tools/cardgen/gen,
# C3 tools/cardgen/gate). The command is invoked as:
#
#   <stage> --root ROOT --shard NNN
#
# and these variables are exported:
#
#   CARDGEN_ROOT CARDGEN_REPO CARDGEN_SHARD
#   CARDGEN_SOURCES          sources/NNN.jsonl          (C1 writes, C2 reads)
#   CARDGEN_DRAFTS           drafts/NNN/                (C2 writes, C3 reads)
#   CARDGEN_SHARD_DIR        shards/NNN/                (C3 writes passed cards)
#   CARDGEN_REJECTS          rejects/NNN/               (C3 writes reasons)
#   CARDGEN_METRICS          metrics/                   (C2: NNN-c2.json, C3: NNN-c3.json)
#   CARDGEN_SCHEMA           v2/data/schema.json
#   CARDGEN_CATALOG          v2/data/catalog.json
#   CARDGEN_EXISTING_CARDS   v2/data/cards              READ ONLY
#
# C2 metrics JSON may include "tokens_per_sec" (number). If the key is
# absent the report says not measured. C3 metrics JSON may include
# "passed", "rejected", and "reasons": {"code": count}.
# Exit 0 from a stage means that shard's stage is done.
#
# This script does not listen. It does not write the live card pack.

set -euo pipefail

RUN_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
REPO=$(cd "$RUN_DIR/../../.." && pwd)
REPORT_PY="$RUN_DIR/report.py"

ROOT="${GALION_KNOWLEDGE_GEN:-/mnt/g/galion/knowledge-gen}"
FROM=0
SHARDS_N=42
TO=""
ONLY=""
FORCE=0
DRY=0
REPORT_ONLY=0
STOP_ON_FAIL=0

usage() {
  cat <<'EOF'
usage: run.sh [--root DIR] [--from N] [--to N] [--shards N] [--shard N]
              [--force] [--dry-run] [--report-only] [--stop-on-fail]

Writes cards only under ROOT (default /mnt/g/galion/knowledge-gen, or
GALION_KNOWLEDGE_GEN). Never writes v2/data/cards or GALION_HORBM_KNOWLEDGE.

Exit codes:
  0  every selected shard finished c1, c2, and c3
  1  one or more shards failed, or a shipped fetch script failed
  2  usage, protected path, missing stage command, or restrictive model id
  3  interrupted; a partial REPORT.md was still written when the root was safe
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --root) ROOT=${2:?--root needs a directory}; shift 2 ;;
    --from) FROM=${2:?--from needs a number}; shift 2 ;;
    --to) TO=${2:?--to needs a number}; shift 2 ;;
    --shards) SHARDS_N=${2:?--shards needs a number}; shift 2 ;;
    --shard) ONLY=${2:?--shard needs a number}; shift 2 ;;
    --force) FORCE=1; shift ;;
    --dry-run) DRY=1; shift ;;
    --report-only) REPORT_ONLY=1; shift ;;
    --stop-on-fail) STOP_ON_FAIL=1; shift ;;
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

declare -a STAGE_CMD
resolve_stage() {
  local env_name="$1"
  local dir="$2"
  shift 2
  STAGE_CMD=()
  local override="${!env_name-}"
  if [[ -n "$override" ]]; then
    if [[ -e "$override" ]] || command -v "$override" >/dev/null 2>&1; then
      STAGE_CMD=("$override")
      return 0
    fi
    echo "missing $env_name=$override" >&2
    return 2
  fi
  if [[ -f "$dir/run.sh" ]]; then
    STAGE_CMD=(bash "$dir/run.sh")
    return 0
  fi
  local name
  for name in "$@"; do
    if [[ "$name" == *.py && -f "$dir/$name" ]]; then
      STAGE_CMD=(python3 "$dir/$name")
      return 0
    fi
    if [[ -f "$dir/$name" && -x "$dir/$name" ]]; then
      STAGE_CMD=("$dir/$name")
      return 0
    fi
  done
  if [[ -f "$dir/Cargo.toml" ]]; then
    STAGE_CMD=(cargo run --release --manifest-path "$dir/Cargo.toml" --)
    return 0
  fi
  if [[ -f "$dir/main.py" ]]; then
    STAGE_CMD=(python3 "$dir/main.py")
    return 0
  fi
  echo "missing stage command in $dir" >&2
  return 2
}

show_cmd() {
  local part
  for part in "${STAGE_CMD[@]}"; do
    printf '%q ' "$part"
  done
  printf '%q ' --root "$ROOT" --shard "$1"
  printf '\n'
}

if [[ "$DRY" -eq 1 ]]; then
  echo "root=$ROOT"
  echo "repo=$REPO"
  echo "shards=$(pad "$FROM")..$(pad "$TO")"
  resolve_stage CARDGEN_C1 "$REPO/tools/cardgen/sources" harvest.py sources.py cardgen-sources || exit 2
  printf 'c1: '; show_cmd "$(pad "$FROM")"
  resolve_stage CARDGEN_C2 "$REPO/tools/cardgen/gen" generate.py gen.py cardgen-gen || exit 2
  printf 'c2: '; show_cmd "$(pad "$FROM")"
  resolve_stage CARDGEN_C3 "$REPO/tools/cardgen/gate" gate.py check.py cardgen-gate || exit 2
  printf 'c3: '; show_cmd "$(pad "$FROM")"
  echo "dry-run: stages resolve. This is not a card pass."
  exit 0
fi

if [[ "$REPORT_ONLY" -eq 1 ]]; then
  if [[ ! -d "$ROOT" ]]; then
    echo "report root is missing: $ROOT" >&2
    exit 2
  fi
  python3 "$REPORT_PY" write --root "$ROOT" --repo "$REPO" --from "$FROM" --to "$TO" --out "$ROOT/REPORT.md"
  exit $?
fi

refuse_restrictive_model

mkdir -p "$ROOT/sources" "$ROOT/drafts" "$ROOT/shards" "$ROOT/rejects" \
  "$ROOT/metrics" "$ROOT/state" "$ROOT/telemetry" "$ROOT/log"

run_fetch() {
  local dir="$REPO/tools/cardgen/gen"
  if [[ -f "$dir/fetch.sh" ]]; then
    echo "fetch: $dir/fetch.sh" >&2
    bash "$dir/fetch.sh"
  elif [[ -f "$dir/fetch.py" ]]; then
    echo "fetch: $dir/fetch.py" >&2
    python3 "$dir/fetch.py"
  else
    echo "fetch: no tools/cardgen/gen/fetch.sh yet; continuing" >&2
  fi
}

if ! run_fetch; then
  echo "fetch failed" >&2
  exit 1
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
    c2) [[ -s "$ROOT/metrics/$shard-c2.json" ]] || compgen -G "$ROOT/drafts/$shard/*.json" >/dev/null ;;
    c3) [[ -s "$ROOT/metrics/$shard-c3.json" ]] || compgen -G "$ROOT/shards/$shard/*.json" >/dev/null || [[ -s "$ROOT/rejects/$shard.jsonl" ]] ;;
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
  python3 "$REPORT_PY" write --root "$ROOT" --repo "$REPO" --from "$FROM" --to "$TO" --out "$ROOT/REPORT.md" || true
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

run_stage_once() {
  local stage="$1" shard="$2"
  local log="$ROOT/log/$shard-$stage.log"
  local csv="$ROOT/telemetry/$shard-$stage.csv"
  export_shard "$shard"
  python3 "$REPORT_PY" state-set --root "$ROOT" --shard "$shard" --stage "$stage" --status running --exit -1
  local start end wall rc
  start=$(now_ms)
  rc=0
  if [[ "$stage" == "c2" || "$stage" == "c3" ]]; then
    # Log the stage directly. A pipe here would make $! the pipe, not the stage,
    # and an interrupt would leave the GPU process running.
    "${STAGE_CMD[@]}" --root "$ROOT" --shard "$shard" >>"$log" 2>&1 &
    stage_pid=$!
    sample_gpu "$csv" "$stage_pid" &
    sampler_pid=$!
    wait "$stage_pid" || rc=$?
    stage_pid=""
    kill "$sampler_pid" 2>/dev/null || true
    wait "$sampler_pid" 2>/dev/null || true
    sampler_pid=""
  else
    "${STAGE_CMD[@]}" --root "$ROOT" --shard "$shard" >>"$log" 2>&1 || rc=$?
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

resolve_for() {
  case "$1" in
    c1) resolve_stage CARDGEN_C1 "$REPO/tools/cardgen/sources" harvest.py sources.py cardgen-sources ;;
    c2) resolve_stage CARDGEN_C2 "$REPO/tools/cardgen/gen" generate.py gen.py cardgen-gen ;;
    c3) resolve_stage CARDGEN_C3 "$REPO/tools/cardgen/gate" gate.py check.py cardgen-gate ;;
    *) return 2 ;;
  esac
}

# Fail before any shard if a stage command is not on disk.
resolve_for c1
resolve_for c2
resolve_for c3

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
  resolve_for c1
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
    resolve_for c1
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
    resolve_for c2
    if ! run_stage c2 "$shard"; then
      any_failed=1
      progress "shard=$shard stage=c2 status=stop-shard"
      if [[ "$STOP_ON_FAIL" -eq 1 ]]; then
        break
      fi
      continue
    fi
  fi

  if stage_satisfied "$shard" c3 && artifact_ok "$shard" c3; then
    progress "shard=$shard stage=c3 status=skip"
  else
    resolve_for c3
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
python3 "$REPORT_PY" write --root "$ROOT" --repo "$REPO" --from "$FROM" --to "$TO" --out "$ROOT/REPORT.md"
report_rc=$?
set -e
progress "report=$ROOT/REPORT.md report_exit=$report_rc"
if [[ "$any_failed" -ne 0 ]]; then
  exit 1
fi
exit "$report_rc"
