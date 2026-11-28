#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
# Copyright (c) 2026 Galion Labs
"""Read cardgen shard artifacts and write REPORT.md. Python standard library only.

Numbers in the report are counted from files this run wrote, or copied from a
stage metrics file, or computed from nvidia-smi samples. Anything else is the
words "not measured". This script does not start a GPU job and does not open
a socket.
"""

from __future__ import annotations

import argparse
import json
import sys
import tempfile
from collections import Counter
from datetime import datetime, timezone
from pathlib import Path

STAGES = ("c1", "c2", "convert", "c3")
CLAIMS = {"fact", "interpretation", "opinion", "contested"}
STRENGTH = {"none", "weak", "moderate", "strong"}
REQUIRED = (
    "id",
    "title",
    "section",
    "category",
    "body",
    "claim_type",
    "sources",
    "evidence_strength",
    "said_by",
    "as_of_date",
    "status",
    "contested_views",
    "related",
)
SKIP_NAMES = {
    "metrics.json",
    "stage.json",
    "shard.json",
    "manifest.json",
    "index.json",
}


def utc_now() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def atomic_write(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(path.suffix + ".tmp")
    tmp.write_text(text, encoding="utf-8")
    tmp.replace(path)


def load_json(path: Path):
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return None


def load_json_line(path: Path):
    if not path.is_file():
        return None
    try:
        first = path.read_text(encoding="utf-8", errors="replace").splitlines()
    except OSError:
        return None
    for line in first:
        line = line.strip()
        if not line:
            continue
        try:
            return json.loads(line)
        except json.JSONDecodeError:
            return None
    return None


def state_path(root: Path, shard: str) -> Path:
    return root / "state" / f"{shard}.json"


def load_state(root: Path, shard: str) -> dict:
    data = load_json(state_path(root, shard))
    if not isinstance(data, dict):
        data = {}
    stages = data.get("stages")
    if not isinstance(stages, dict):
        data["stages"] = {}
    data["shard"] = shard
    return data


def save_state(root: Path, shard: str, data: dict) -> None:
    data["shard"] = shard
    data["updated"] = utc_now()
    atomic_write(
        state_path(root, shard),
        json.dumps(data, indent=2, sort_keys=True) + "\n",
    )


def is_card(obj) -> bool:
    if not isinstance(obj, dict):
        return False
    if any(key not in obj for key in REQUIRED):
        return False
    if obj.get("claim_type") not in CLAIMS:
        return False
    if obj.get("evidence_strength") not in STRENGTH:
        return False
    if not isinstance(obj.get("sources"), list):
        return False
    if not isinstance(obj.get("id"), str) or not obj["id"]:
        return False
    return True


def iter_card_paths(shard_dir: Path):
    if not shard_dir.is_dir():
        return
    roots = [shard_dir]
    nested = shard_dir / "cards"
    if nested.is_dir():
        roots.append(nested)
    for folder in roots:
        for path in sorted(folder.glob("*.json")):
            if path.name in SKIP_NAMES or path.name.startswith("metrics"):
                continue
            yield path


def count_passed(shard_dir: Path) -> int:
    found = 0
    for path in iter_card_paths(shard_dir):
        obj = load_json(path)
        if is_card(obj):
            found += 1
    return found


def passed_roots(root: Path, shard: str) -> list[Path]:
    """C3 writes shards/NNN/*.json under its --out. The runner uses gate/<shard>/."""
    found = []
    for path in (
        root / "gate" / shard / "shards",
        root / "shards" / shard,
    ):
        if path.is_dir():
            found.append(path)
    direct = root / "shards"
    if direct.is_dir() and not found:
        nested = direct / shard
        if nested.is_dir():
            found.append(nested)
    return found


def count_passed_shard(root: Path, shard: str) -> int:
    total = 0
    seen = set()
    for base in passed_roots(root, shard):
        for path in base.rglob("*.json"):
            if "rejects" in path.parts or path.name in SKIP_NAMES or path.name.startswith("metrics"):
                continue
            key = str(path)
            if key in seen:
                continue
            seen.add(key)
            obj = load_json(path)
            if is_card(obj):
                total += 1
    return total


def reason_list(obj) -> list[str]:
    if isinstance(obj, str) and obj.strip():
        return [obj.strip()]
    if not isinstance(obj, dict):
        return ["unspecified"]
    found: list[str] = []
    for key in ("reason", "reject_reason", "code", "error"):
        value = obj.get(key)
        if isinstance(value, str) and value.strip():
            found.append(value.strip())
    extra = obj.get("reasons")
    if isinstance(extra, list):
        for item in extra:
            if isinstance(item, str) and item.strip():
                found.append(item.strip())
            elif isinstance(item, dict):
                found.extend(r for r in reason_list(item) if r != "unspecified")
    if not found:
        return ["unspecified"]
    return found


def consume_reject_obj(obj, counter: Counter, records: list[int]) -> None:
    if isinstance(obj, dict) and isinstance(obj.get("reasons"), dict):
        used = False
        for key, value in obj["reasons"].items():
            if isinstance(key, str) and isinstance(value, int) and not isinstance(value, bool) and value >= 0:
                counter[key] += value
                used = True
        if used:
            rejected = obj.get("rejected")
            if isinstance(rejected, int) and not isinstance(rejected, bool) and rejected >= 0:
                records[0] += rejected
            else:
                records[0] += sum(
                    value
                    for value in obj["reasons"].values()
                    if isinstance(value, int) and not isinstance(value, bool) and value >= 0
                )
            return
    reasons = reason_list(obj)
    for reason in reasons:
        counter[reason] += 1
    records[0] += 1


def read_reject_file(path: Path, counter: Counter, records: list[int]) -> None:
    if path.suffix == ".jsonl" or path.name.endswith(".jsonl"):
        try:
            lines = path.read_text(encoding="utf-8").splitlines()
        except OSError:
            return
        for line in lines:
            line = line.strip()
            if not line:
                continue
            try:
                obj = json.loads(line)
            except json.JSONDecodeError:
                counter["unparseable"] += 1
                records[0] += 1
                continue
            consume_reject_obj(obj, counter, records)
        return
    obj = load_json(path)
    if obj is None:
        counter["unparseable"] += 1
        records[0] += 1
        return
    if is_card(obj) and not any(key in obj for key in ("reason", "reject_reason", "reasons", "error")):
        return
    consume_reject_obj(obj, counter, records)


def count_rejects(root: Path, shard: str) -> tuple[int, Counter]:
    counter: Counter = Counter()
    records = [0]
    paths = [
        root / "rejects" / f"{shard}.jsonl",
        root / "gate" / shard / "rejects.jsonl",
    ]
    for folder in (root / "gate" / shard / "rejects", root / "rejects" / shard):
        if folder.is_dir():
            paths.extend(sorted(folder.glob("*.json")))
            paths.extend(sorted(folder.glob("*.jsonl")))
    seen = set()
    for path in paths:
        if not path.is_file():
            continue
        key = str(path.resolve()) if path.exists() else str(path)
        if key in seen:
            continue
        seen.add(key)
        read_reject_file(path, counter, records)
    return records[0], counter


def as_float(value):
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        return None
    return float(value)


def metric_number(obj, *keys):
    if not isinstance(obj, dict):
        return None
    for key in keys:
        number = as_float(obj.get(key))
        if number is not None:
            return number
    return None


def read_metrics(path: Path):
    obj = load_json(path)
    return obj if isinstance(obj, dict) else None


def parse_telemetry(paths: list[Path]) -> dict | None:
    utils: list[float] = []
    mems: list[float] = []
    powers: list[float] = []
    saw_file = False
    for path in paths:
        if not path.is_file():
            continue
        saw_file = True
        try:
            text = path.read_text(encoding="utf-8", errors="replace")
        except OSError:
            continue
        if "not measured" in text and "," not in text:
            continue
        for line in text.splitlines():
            if not line.strip() or line.lower().startswith("unix"):
                continue
            parts = [part.strip() for part in line.split(",")]
            if len(parts) < 2:
                continue

            def num(index: int):
                if index >= len(parts):
                    return None
                raw = parts[index]
                if raw in ("", "[N/A]", "N/A", "not measured"):
                    return None
                try:
                    return float(raw)
                except ValueError:
                    return None

            util = num(1)
            mem = num(2)
            power = num(3)
            if util is not None:
                utils.append(util)
            if mem is not None:
                mems.append(mem)
            if power is not None:
                powers.append(power)
    if not saw_file or (not utils and not mems and not powers):
        return None
    return {"util": utils, "mem": mems, "power": powers}


def mean(values: list[float]):
    if not values:
        return None
    return sum(values) / len(values)


def licence_text(value) -> str:
    return value.strip() if isinstance(value, str) else ""


def restrictive_licence(text: str) -> bool:
    low = text.lower().replace("_", "-")
    return (
        "non-commercial" in low
        or "noncommercial" in low
        or "cc-by-nc" in low
        or "qwen-research" in low
    )


def record_licence(result: dict, text: str) -> None:
    result["parsed"] += 1
    if not text.strip():
        result["missing_licence"] += 1
    if restrictive_licence(text):
        result["restrictive"] += 1


def scan_sources(path: Path) -> dict:
    """Count licences on passages, including C1's nested passages[] field."""
    result = {"parsed": 0, "missing_licence": 0, "restrictive": 0, "status": "not measured"}
    if not path.is_file():
        return result
    try:
        lines = path.read_text(encoding="utf-8", errors="replace").splitlines()
    except OSError:
        return result
    for line in lines:
        line = line.strip()
        if not line:
            continue
        try:
            obj = json.loads(line)
        except json.JSONDecodeError:
            continue
        if not isinstance(obj, dict):
            continue
        nested = obj.get("passages")
        if isinstance(nested, list):
            for passage in nested:
                if not isinstance(passage, dict):
                    continue
                record_licence(result, licence_text(passage.get("licence", passage.get("license", ""))))
            continue
        if "licence" in obj or "license" in obj or "text" in obj or "passage" in obj:
            record_licence(result, licence_text(obj.get("licence", obj.get("license", ""))))
    if result["parsed"]:
        result["status"] = "measured"
    return result


def log_number(text: str, key: str):
    found = None
    for line in text.splitlines():
        if key not in line:
            continue
        tail = line.split(key, 1)[1].lstrip("= ").split()
        if not tail:
            continue
        token = tail[0]
        if token == "not":
            found = None
            continue
        try:
            found = float(token)
        except ValueError:
            found = None
    return found


def stage_log_number(root: Path, shard: str, stage: str, key: str):
    path = root / "log" / f"{shard}-{stage}.log"
    if not path.is_file():
        return None
    try:
        return log_number(path.read_text(encoding="utf-8", errors="replace"), key)
    except OSError:
        return None


def stage_block(state: dict, stage: str) -> dict:
    block = state.get("stages", {}).get(stage)
    return block if isinstance(block, dict) else {}


def fmt_num(value, digits: int) -> str:
    if value is None:
        return "not measured"
    return f"{value:.{digits}f}"


def fmt_rate(value) -> str:
    if value is None:
        return "not measured"
    return f"{value * 100:.1f}%"


def cell(text: str) -> str:
    return str(text).replace("|", "/").replace("\n", " ")


def pass_rate(passed: int, rejected: int):
    total = passed + rejected
    if total <= 0:
        return None
    return passed / total


def end_rate(passed: int, passages_in: int):
    if passages_in <= 0:
        return None
    return passed / passages_in


def judge(stage_errors: bool, passed: int, passages_in: int, min_rate: float) -> str:
    if stage_errors:
        return "FAIL"
    rate = end_rate(passed, passages_in)
    if rate is None or rate < min_rate:
        return "WARN"
    return "PASS"


def count_passages(path: Path) -> int:
    """Passage objects C1 stored, or one flat source line when it has text."""
    if not path.is_file():
        return 0
    try:
        lines = path.read_text(encoding="utf-8", errors="replace").splitlines()
    except OSError:
        return 0
    found = 0
    for line in lines:
        line = line.strip()
        if not line:
            continue
        try:
            obj = json.loads(line)
        except json.JSONDecodeError:
            continue
        if not isinstance(obj, dict):
            continue
        nested = obj.get("passages")
        if isinstance(nested, list):
            for passage in nested:
                if isinstance(passage, dict) and (
                    isinstance(passage.get("text"), str) or isinstance(passage.get("passage"), str)
                ):
                    text = passage.get("text") or passage.get("passage") or ""
                    if str(text).strip():
                        found += 1
            continue
        text = obj.get("text") or obj.get("passage") or ""
        if isinstance(text, str) and text.strip():
            found += 1
    return found


def count_c2_cards(directory: Path) -> int:
    if not directory.is_dir():
        return 0
    found = 0
    for path in directory.glob("*.json"):
        if path.name.startswith("miss") or path.name in SKIP_NAMES:
            continue
        obj = load_json(path)
        if isinstance(obj, dict) and isinstance(obj.get("id"), str) and obj["id"]:
            found += 1
    return found


def count_c2_misses(path: Path) -> Counter:
    counter: Counter = Counter()
    if not path.is_file():
        return counter
    try:
        lines = path.read_text(encoding="utf-8", errors="replace").splitlines()
    except OSError:
        return counter
    for line in lines:
        line = line.strip()
        if not line:
            continue
        try:
            obj = json.loads(line)
        except json.JSONDecodeError:
            counter["unparseable"] += 1
            continue
        if not isinstance(obj, dict):
            counter["unspecified"] += 1
            continue
        reason = obj.get("reason") or obj.get("code") or "unspecified"
        if isinstance(reason, str) and reason.strip():
            counter[reason.strip()] += 1
        else:
            counter["unspecified"] += 1
    return counter


def c2_limit(root: Path):
    options = load_json(root / "state" / "options.json")
    if not isinstance(options, dict):
        return None
    limit = options.get("c2_limit")
    if isinstance(limit, bool) or not isinstance(limit, int) or limit < 0:
        return None
    return limit


def build(root: Path, shards: list[str], min_rate: float = 0.5) -> dict:
    rows = []
    reason_total: Counter = Counter()
    miss_total: Counter = Counter()
    passed_total = 0
    rejected_total = 0
    passages_total = 0
    cards_total = 0
    misses_total = 0
    token_values = []
    gpu_utils: list[float] = []
    gpu_mems: list[float] = []
    gpu_powers: list[float] = []
    gpu_samples = 0
    wall_values = []
    done = 0
    failed = 0
    pending = 0
    notes = []

    for shard in shards:
        state = load_state(root, shard)
        statuses = {stage: stage_block(state, stage).get("status", "pending") for stage in STAGES}
        if all(statuses[stage] == "done" for stage in STAGES):
            done += 1
            outcome = "done"
        elif any(statuses[stage] == "failed" for stage in STAGES):
            failed += 1
            outcome = "failed"
        else:
            pending += 1
            outcome = "pending"

        passed = count_passed_shard(root, shard)
        rejected, reasons = count_rejects(root, shard)
        c2 = read_metrics(root / "metrics" / f"{shard}-c2.json")
        c3 = read_metrics(root / "metrics" / f"{shard}-c3.json")
        report_line = load_json_line(root / "gate" / shard / "gate-report.jsonl")
        if rejected == 0 and isinstance(c3, dict) and isinstance(c3.get("reasons"), dict):
            extra: Counter = Counter()
            holder = [0]
            consume_reject_obj(c3, extra, holder)
            if extra:
                reasons = extra
                if holder[0]:
                    rejected = holder[0]
        if passed == 0 and rejected == 0 and isinstance(report_line, dict):
            header_passed = metric_number(report_line, "passed")
            header_rejected = metric_number(report_line, "rejected")
            if header_passed is not None:
                passed = int(header_passed)
            if header_rejected is not None:
                rejected = int(header_rejected)
        passed_total += passed
        rejected_total += rejected
        reason_total.update(reasons)
        tokens = metric_number(c2, "tokens_per_sec", "tokens_per_second", "tok_s")
        if tokens is None:
            tokens = stage_log_number(root, shard, "c2", "predicted_tokens_per_s_mean")
        if tokens is not None:
            token_values.append(tokens)
        c3_passed = metric_number(c3, "passed")
        c3_rejected = metric_number(c3, "rejected")
        if c3_passed is not None and int(c3_passed) != passed:
            notes.append(
                f"shard {shard}: passed files {passed}, c3 metrics passed {int(c3_passed)}"
            )
        if c3_rejected is not None and int(c3_rejected) != rejected:
            notes.append(
                f"shard {shard}: reject records {rejected}, c3 metrics rejected {int(c3_rejected)}"
            )

        telemetry = parse_telemetry(
            [root / "telemetry" / f"{shard}-c2.csv", root / "telemetry" / f"{shard}-c3.csv"]
        )
        gpu_mean = None
        gpu_max = None
        gpu_n = 0
        gpu_from_log = False
        if telemetry and telemetry["util"]:
            gpu_n = len(telemetry["util"])
            gpu_mean = mean(telemetry["util"])
            gpu_max = max(telemetry["util"])
            gpu_utils.extend(telemetry["util"])
            gpu_samples += gpu_n
        else:
            logged_gpu = stage_log_number(root, shard, "c2", "gpu_util_pct_mean")
            if logged_gpu is not None:
                gpu_mean = logged_gpu
                gpu_max = logged_gpu
                gpu_from_log = True
        if telemetry:
            gpu_mems.extend(telemetry["mem"])
            gpu_powers.extend(telemetry["power"])

        walls = []
        wall_known = True
        for stage in STAGES:
            wall = as_float(stage_block(state, stage).get("wall_s"))
            if wall is None:
                wall_known = False
            else:
                walls.append(wall)
        shard_wall = sum(walls) if wall_known and walls else None
        if shard_wall is not None:
            wall_values.append(shard_wall)

        sources = scan_sources(root / "sources" / f"{shard}.jsonl")
        passages = count_passages(root / "sources" / f"{shard}.jsonl")
        c2_cards = count_c2_cards(root / "drafts" / shard)
        c2_misses = count_c2_misses(root / "drafts" / shard / "misses.jsonl")
        top = ", ".join(f"{name} {count}" for name, count in reasons.most_common(3)) or "none"
        miss_top = ", ".join(f"{name} {count}" for name, count in c2_misses.most_common(3)) or "none"
        rows.append(
            {
                "shard": shard,
                "outcome": outcome,
                "c1": statuses["c1"],
                "c2": statuses["c2"],
                "convert": statuses["convert"],
                "c3": statuses["c3"],
                "passages": passages,
                "c2_cards": c2_cards,
                "c2_misses": sum(c2_misses.values()),
                "miss_reasons": miss_top,
                "passed": passed,
                "rejected": rejected,
                "rate": end_rate(passed, passages),
                "gate_rate": pass_rate(passed, rejected),
                "gpu_from_log": gpu_from_log,
                "tokens_per_sec": tokens,
                "gpu_mean": gpu_mean,
                "gpu_max": gpu_max,
                "gpu_n": gpu_n,
                "wall_s": shard_wall,
                "reasons": top,
                "sources_parsed": sources["parsed"] if sources["status"] == "measured" else None,
                "sources_restrictive": sources["restrictive"] if sources["status"] == "measured" else None,
                "sources_missing_licence": sources["missing_licence"] if sources["status"] == "measured" else None,
            }
        )
        miss_total.update(c2_misses)

    limit = c2_limit(root)
    if limit is not None:
        remaining = limit
        for row in rows:
            take = min(row["passages"], remaining)
            row["passages"] = take
            row["rate"] = end_rate(row["passed"], take)
            remaining -= take
    passages_total = sum(row["passages"] for row in rows)
    cards_total = sum(row["c2_cards"] for row in rows)
    misses_total = sum(row["c2_misses"] for row in rows)

    stage_errors = (not shards) or failed > 0 or pending > 0 or done != len(shards)
    result = judge(stage_errors, passed_total, passages_total, min_rate)
    rate = end_rate(passed_total, passages_total)
    gate = pass_rate(passed_total, rejected_total)

    token_mean = mean(token_values)
    lines = [
        "# Knowledge card generation report",
        "",
        f"Written: {utc_now()}",
        f"Root: `{root}`",
        "",
        f"result: {result}",
        "",
        "PASS requires every stage done and gate-passed / passages-in at or above the minimum. The gate-only rate ignores C2 misses and is not the pass line. A finished run under the passage rate is WARN. A stage error or a shard still pending is FAIL.",
        "",
        "A number below was counted from those files, copied from a stage log, or reduced from nvidia-smi samples taken for the whole c2 and c3 process, including startup. Where that input was absent the cell says not measured.",
        "",
        "## Totals",
        "",
        f"- shards requested: {len(shards)}",
        f"- shards done: {done}",
        f"- shards failed: {failed}",
        f"- shards pending: {pending}",
        f"- passages in: {passages_total}",
        f"- C2 cards: {cards_total}",
        f"- C2 misses: {misses_total}",
        f"- gate passed: {passed_total}",
        f"- gate rejected: {rejected_total}",
        f"- pass rate (gate passed / passages in): {fmt_rate(rate)}",
        f"- gate-only rate (gate passed / gate passed + gate rejected): {fmt_rate(gate)}",
        f"- minimum pass rate: {min_rate * 100:.0f}%",
        f"- tokens/s mean of reported shards: {fmt_num(token_mean, 2)} ({len(token_values)} of {len(shards)} shards reported)",
        f"- GPU util mean: {fmt_num(mean(gpu_utils), 1)} percent over {gpu_samples} nvidia-smi samples"
        if gpu_utils
        else "- GPU util mean: not measured",
        f"- GPU memory mean: {fmt_num(mean(gpu_mems), 0)} MiB"
        if gpu_mems
        else "- GPU memory mean: not measured",
        f"- GPU power mean: {fmt_num(mean(gpu_powers), 1)} W"
        if gpu_powers
        else "- GPU power mean: not measured",
        f"- wall time, sum of per-stage clocks: {fmt_num(sum(wall_values), 3)} s ({len(wall_values)} of {len(shards)} shards had every stage clock)"
        if wall_values
        else "- wall time: not measured",
        "",
        "## Per shard",
        "",
        "| shard | stages | passages | C2 cards | C2 misses | gate passed | gate rejected | pass rate | gate-only | tokens/s | GPU util mean | wall s |",
        "| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | ---: |",
    ]
    for row in rows:
        gpu = "not measured"
        if row["gpu_mean"] is not None and row.get("gpu_from_log"):
            gpu = f"{row['gpu_mean']:.1f}% (stage log)"
        elif row["gpu_mean"] is not None:
            gpu = f"{row['gpu_mean']:.1f}% n={row['gpu_n']} max={row['gpu_max']:.1f}%"
        stages = f"{row['c1']}/{row['c2']}/{row['convert']}/{row['c3']}"
        lines.append(
            "| {shard} | {stages} | {passages} | {cards} | {misses} | {passed} | {rejected} | {rate} | {gate} | {tokens} | {gpu} | {wall} |".format(
                shard=cell(row["shard"]),
                stages=cell(stages),
                passages=row["passages"],
                cards=row["c2_cards"],
                misses=row["c2_misses"],
                rate=fmt_rate(row["rate"]),
                gate=fmt_rate(row["gate_rate"]),
                passed=row["passed"],
                rejected=row["rejected"],
                tokens=fmt_num(row["tokens_per_sec"], 2),
                gpu=cell(gpu),
                wall=fmt_num(row["wall_s"], 3),
            )
        )
    lines.extend(["", "## C2 misses", ""])
    if miss_total:
        lines.append("| reason | count |")
        lines.append("| --- | ---: |")
        for name, count in miss_total.most_common():
            lines.append(f"| {cell(name)} | {count} |")
    else:
        lines.append("No C2 miss lines.")
    lines.extend(["", "## Gate reject reasons", ""])
    if reason_total:
        lines.append("| reason | count |")
        lines.append("| --- | ---: |")
        for name, count in reason_total.most_common():
            lines.append(f"| {cell(name)} | {count} |")
    else:
        lines.append("No reject records.")
    lines.extend(["", "## Source lines", ""])
    restrictive_total = 0
    missing_total = 0
    parsed_total = 0
    unmeasured = 0
    for row in rows:
        if row["sources_parsed"] is None:
            unmeasured += 1
            continue
        parsed_total += row["sources_parsed"]
        missing_total += row["sources_missing_licence"] or 0
        restrictive_total += row["sources_restrictive"] or 0
    if parsed_total:
        lines.append(f"- source JSONL objects parsed: {parsed_total}")
        lines.append(f"- objects missing licence/license: {missing_total}")
        lines.append(f"- objects with a restrictive licence string: {restrictive_total}")
    else:
        lines.append("- source licences: not measured")
    if unmeasured:
        lines.append(f"- shards whose source JSONL was missing or not JSON: {unmeasured} (not measured)")
    if notes:
        lines.extend(["", "## Disagreements", ""])
        for note in notes:
            lines.append(f"- {note}")
    lines.extend(
        [
            "",
            "## How to read a pass",
            "",
            "result: PASS means every requested shard finished c1, c2, convert, and c3, and gate passed / passages in is at least the minimum. The gate-only rate is the share of drafts the gate kept. It does not count a C2 miss. WARN means the stages finished and the passage rate is below the minimum, or no passage went in. FAIL means a stage failed or a shard is still pending. tokens/s and GPU percent stay not measured until a log line or an nvidia-smi sample exists.",
            "",
        ]
    )
    return {
        "result": result,
        "passed": passed_total,
        "rejected": rejected_total,
        "passages": passages_total,
        "c2_cards": cards_total,
        "c2_misses": misses_total,
        "done": done,
        "failed": failed,
        "pending": pending,
        "rows": rows,
        "markdown": "\n".join(lines) + "\n",
        "restrictive": restrictive_total,
    }


def shard_list(start: int, end: int) -> list[str]:
    if end < start:
        raise SystemExit("`--to` is before `--from`")
    return [f"{number:03d}" for number in range(start, end + 1)]


def assert_outside_repo(root: Path, repo: Path | None) -> None:
    root_s = str(root.resolve()) if root.exists() else str(root)
    if repo is None:
        return
    repo_s = str(repo.resolve()) if repo.exists() else str(repo)
    if root_s == repo_s or root_s.startswith(repo_s + "/"):
        raise SystemExit(f"refusing to write inside the git repo: {root}")


def cmd_state_get(args) -> int:
    state = load_state(Path(args.root), args.shard)
    status = stage_block(state, args.stage).get("status", "pending")
    print(status)
    return 0


def cmd_state_set(args) -> int:
    root = Path(args.root)
    state = load_state(root, args.shard)
    block = stage_block(state, args.stage)
    block["status"] = args.status
    if args.exit is not None:
        block["exit"] = args.exit
    if args.wall is not None:
        block["wall_s"] = args.wall
    if args.note:
        block["note"] = args.note
    state.setdefault("stages", {})[args.stage] = block
    save_state(root, args.shard, state)
    return 0


def cmd_licence(args) -> int:
    info = scan_sources(Path(args.root) / "sources" / f"{args.shard}.jsonl")
    if info["status"] != "measured":
        print("licence not measured")
        return 0
    print(
        f"licence lines={info['parsed']} missing={info['missing_licence']} restrictive={info['restrictive']}"
    )
    if info["restrictive"]:
        return 1
    return 0


def cmd_write(args) -> int:
    root = Path(args.root)
    repo = Path(args.repo) if args.repo else None
    assert_outside_repo(root, repo)
    shards = shard_list(args.start, args.end)
    min_rate = args.min_pass_rate
    if min_rate > 1:
        min_rate = min_rate / 100
    if min_rate < 0 or min_rate > 1:
        raise SystemExit("--min-pass-rate must be between 0 and 1, or a percent from 1 to 100")
    report = build(root, shards, min_rate)
    out = Path(args.out) if args.out else root / "REPORT.md"
    assert_outside_repo(out.parent, repo)
    atomic_write(out, report["markdown"])
    print(
        f"result: {report['result']} passed={report['passed']} rejected={report['rejected']} report={out}"
    )
    if report["result"] == "PASS":
        return 0
    if report["result"] == "WARN":
        return 4
    return 1


def sample_card(card_id: str) -> dict:
    return {
        "id": card_id,
        "title": "Example",
        "section": "world",
        "category": "science",
        "body": "A sentence from the source.\n",
        "claim_type": "fact",
        "sources": [
            {
                "title": "Example source",
                "url": "https://example.org/a",
                "author": "Example",
                "date": "2020",
                "accessed": "2026-11-28",
            }
        ],
        "evidence_strength": "moderate",
        "said_by": "Example",
        "as_of_date": "2020",
        "status": "sourced - needs review",
        "contested_views": [],
        "related": [],
    }


def mark_done(root: Path, shard: str, walls: dict) -> None:
    for stage, wall in walls.items():
        state = load_state(root, shard)
        state.setdefault("stages", {})[stage] = {"status": "done", "exit": 0, "wall_s": wall}
        save_state(root, shard, state)


def cmd_self_check(_args) -> int:
    with tempfile.TemporaryDirectory(prefix="cardgen-report-") as tmp:
        root = Path(tmp)
        errors = []
        passed_dir = root / "gate" / "001" / "shards" / "000"
        passed_dir.mkdir(parents=True)
        (passed_dir / "example-card.json").write_text(
            json.dumps(sample_card("example-card")) + "\n", encoding="utf-8"
        )
        reject_dir = root / "gate" / "001" / "rejects"
        reject_dir.mkdir()
        for index in range(9):
            (reject_dir / f"{index:04}-bad.json").write_text(
                json.dumps({"id": f"bad-{index}", "reasons": [{"code": "span_not_in_source", "detail": "no"}]})
                + "\n",
                encoding="utf-8",
            )
        (root / "metrics").mkdir()
        (root / "metrics" / "001-c2.json").write_text(
            json.dumps({"tokens_per_sec": 12.5}) + "\n", encoding="utf-8"
        )
        (root / "telemetry").mkdir()
        (root / "telemetry" / "001-c2.csv").write_text(
            "unix_ms,util_gpu,mem_used_mib,power_w\n1,10,100,5\n2,30,300,15\n",
            encoding="utf-8",
        )
        (root / "sources").mkdir()
        passages = [{"text": f"Passage {index} from the source.", "licence": "CC-BY-4.0"} for index in range(10)]
        (root / "sources" / "001.jsonl").write_text(
            json.dumps({"topic_id": "t", "status": "ok", "passages": passages}) + "\n",
            encoding="utf-8",
        )
        drafts = root / "drafts" / "001"
        drafts.mkdir(parents=True)
        (drafts / "example-card.json").write_text(
            json.dumps(sample_card("example-card")) + "\n", encoding="utf-8"
        )
        misses = []
        for index in range(9):
            misses.append(json.dumps({"passage_id": f"p{index}", "reason": "draft_json", "answer": "I don't know."}))
        (drafts / "misses.jsonl").write_text("\n".join(misses) + "\n", encoding="utf-8")
        mark_done(root, "001", {"c1": 1.0, "c2": 2.0, "convert": 0.0, "c3": 3.0})
        low = build(root, ["001"])
        if low["result"] != "WARN":
            errors.append(f"low rate {low['result']}")
        if low["passed"] != 1 or low["rejected"] != 9:
            errors.append(f"counts {low['passed']} {low['rejected']}")
        if low["passages"] != 10 or low["c2_cards"] != 1 or low["c2_misses"] != 9:
            errors.append(
                f"pipeline {low['passages']} cards {low['c2_cards']} misses {low['c2_misses']}"
            )
        if "draft_json" not in low["markdown"]:
            errors.append("miss reason hidden")
        if "gate-only rate" not in low["markdown"]:
            errors.append("gate-only line missing")
        if low["rows"][0]["tokens_per_sec"] != 12.5:
            errors.append("tokens")
        if low["rows"][0]["gpu_mean"] != 20.0:
            errors.append(f"gpu {low['rows'][0]['gpu_mean']}")
        if low["rows"][0]["wall_s"] != 6.0:
            errors.append(f"wall {low['rows'][0]['wall_s']}")
        nested = scan_sources(root / "sources" / "001.jsonl")
        if nested["parsed"] != 10 or nested["missing_licence"] != 0:
            errors.append(f"nested licence {nested}")
        high_dir = root / "gate" / "002" / "shards" / "000"
        high_dir.mkdir(parents=True)
        for name in ("one", "two"):
            (high_dir / f"{name}.json").write_text(
                json.dumps(sample_card(name)) + "\n", encoding="utf-8"
            )
        (root / "sources" / "002.jsonl").write_text(
            json.dumps(
                {
                    "topic_id": "u",
                    "status": "ok",
                    "passages": [
                        {"text": "One.", "licence": "CC-BY-4.0"},
                        {"text": "Two.", "licence": "CC-BY-4.0"},
                    ],
                }
            )
            + "\n",
            encoding="utf-8",
        )
        high_drafts = root / "drafts" / "002"
        high_drafts.mkdir(parents=True)
        for name in ("one", "two"):
            (high_drafts / f"{name}.json").write_text(
                json.dumps(sample_card(name)) + "\n", encoding="utf-8"
            )
        mark_done(root, "002", {"c1": 1.0, "c2": 1.0, "convert": 1.0, "c3": 1.0})
        high = build(root, ["002"], 0.5)
        if high["result"] != "PASS":
            errors.append(f"high rate {high['result']}")
        state = load_state(root, "002")
        state["stages"]["c3"] = {"status": "failed", "exit": 1, "wall_s": 1.0}
        save_state(root, "002", state)
        failed = build(root, ["002"], 0.5)
        if failed["result"] != "FAIL":
            errors.append(f"stage error {failed['result']}")
        if errors:
            print("self-check FAIL " + "; ".join(errors))
            return 1
        print("self-check PASS")
        return 0


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="cardgen report and shard state")
    sub = parser.add_subparsers(dest="cmd", required=True)

    get = sub.add_parser("state-get")
    get.add_argument("--root", required=True)
    get.add_argument("--shard", required=True)
    get.add_argument("--stage", required=True, choices=STAGES)
    get.set_defaults(func=cmd_state_get)

    put = sub.add_parser("state-set")
    put.add_argument("--root", required=True)
    put.add_argument("--shard", required=True)
    put.add_argument("--stage", required=True, choices=STAGES)
    put.add_argument("--status", required=True, choices=("pending", "running", "done", "failed"))
    put.add_argument("--exit", type=int)
    put.add_argument("--wall", type=float)
    put.add_argument("--note", default="")
    put.set_defaults(func=cmd_state_set)

    lic = sub.add_parser("licence")
    lic.add_argument("--root", required=True)
    lic.add_argument("--shard", required=True)
    lic.set_defaults(func=cmd_licence)

    write = sub.add_parser("write")
    write.add_argument("--root", required=True)
    write.add_argument("--repo", default="")
    write.add_argument("--from", dest="start", type=int, required=True)
    write.add_argument("--to", dest="end", type=int, required=True)
    write.add_argument("--out", default="")
    write.add_argument("--min-pass-rate", type=float, default=0.5)
    write.set_defaults(func=cmd_write)

    check = sub.add_parser("self-check")
    check.set_defaults(func=cmd_self_check)

    args = parser.parse_args(argv)
    return args.func(args)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
