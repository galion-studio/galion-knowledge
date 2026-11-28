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

STAGES = ("c1", "c2", "c3")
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
    paths = [root / "rejects" / f"{shard}.jsonl", root / "shards" / shard / "rejects.jsonl"]
    folder = root / "rejects" / shard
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


def scan_sources(path: Path) -> dict:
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
        result["parsed"] += 1
        licence = obj.get("licence", obj.get("license", ""))
        text = licence if isinstance(licence, str) else ""
        if not text.strip():
            result["missing_licence"] += 1
        low = text.lower().replace("_", "-")
        if (
            "non-commercial" in low
            or "noncommercial" in low
            or "cc-by-nc" in low
            or "qwen-research" in low
        ):
            result["restrictive"] += 1
    if result["parsed"]:
        result["status"] = "measured"
    return result


def stage_block(state: dict, stage: str) -> dict:
    block = state.get("stages", {}).get(stage)
    return block if isinstance(block, dict) else {}


def fmt_num(value, digits: int) -> str:
    if value is None:
        return "not measured"
    return f"{value:.{digits}f}"


def cell(text: str) -> str:
    return str(text).replace("|", "/").replace("\n", " ")


def build(root: Path, shards: list[str]) -> dict:
    rows = []
    reason_total: Counter = Counter()
    passed_total = 0
    rejected_total = 0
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

        passed = count_passed(root / "shards" / shard)
        rejected, reasons = count_rejects(root, shard)
        c2 = read_metrics(root / "metrics" / f"{shard}-c2.json")
        c3 = read_metrics(root / "metrics" / f"{shard}-c3.json")
        if rejected == 0 and isinstance(c3, dict) and isinstance(c3.get("reasons"), dict):
            extra: Counter = Counter()
            holder = [0]
            consume_reject_obj(c3, extra, holder)
            if extra:
                reasons = extra
                if holder[0]:
                    rejected = holder[0]
        passed_total += passed
        rejected_total += rejected
        reason_total.update(reasons)
        tokens = metric_number(c2, "tokens_per_sec", "tokens_per_second", "tok_s")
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
        if telemetry and telemetry["util"]:
            gpu_n = len(telemetry["util"])
            gpu_mean = mean(telemetry["util"])
            gpu_max = max(telemetry["util"])
            gpu_utils.extend(telemetry["util"])
            gpu_samples += gpu_n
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
        top = ", ".join(f"{name} {count}" for name, count in reasons.most_common(3)) or "none"
        rows.append(
            {
                "shard": shard,
                "outcome": outcome,
                "c1": statuses["c1"],
                "c2": statuses["c2"],
                "c3": statuses["c3"],
                "passed": passed,
                "rejected": rejected,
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

    result = "PASS" if shards and done == len(shards) and failed == 0 and pending == 0 else "FAIL"
    if not shards:
        result = "FAIL"

    token_mean = mean(token_values)
    lines = [
        "# Knowledge card generation report",
        "",
        f"Written: {utc_now()}",
        f"Root: `{root}`",
        "",
        f"result: {result}",
        "",
        "A number below was counted from shard files, copied from a stage metrics file, or reduced from nvidia-smi samples taken for the whole c2 and c3 process, including startup. Where that input was absent the cell says not measured.",
        "",
        "## Totals",
        "",
        f"- shards requested: {len(shards)}",
        f"- shards done: {done}",
        f"- shards failed: {failed}",
        f"- shards pending: {pending}",
        f"- cards passed (files that match the Knowledge V2 card shape): {passed_total}",
        f"- cards rejected (reject records): {rejected_total}",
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
        f"- wall time, sum of per-stage clocks: {fmt_num(sum(wall_values), 3)} s ({len(wall_values)} of {len(shards)} shards had all three stage clocks)"
        if wall_values
        else "- wall time: not measured",
        "",
        "## Per shard",
        "",
        "| shard | result | c1 | c2 | c3 | passed | rejected | tokens/s | GPU util mean | wall s | top reasons |",
        "| --- | --- | --- | --- | --- | ---: | ---: | ---: | --- | ---: | --- |",
    ]
    for row in rows:
        gpu = "not measured"
        if row["gpu_mean"] is not None:
            gpu = f"{row['gpu_mean']:.1f}% n={row['gpu_n']} max={row['gpu_max']:.1f}%"
        lines.append(
            "| {shard} | {outcome} | {c1} | {c2} | {c3} | {passed} | {rejected} | {tokens} | {gpu} | {wall} | {reasons} |".format(
                shard=cell(row["shard"]),
                outcome=cell(row["outcome"]),
                c1=cell(row["c1"]),
                c2=cell(row["c2"]),
                c3=cell(row["c3"]),
                passed=row["passed"],
                rejected=row["rejected"],
                tokens=fmt_num(row["tokens_per_sec"], 2),
                gpu=cell(gpu),
                wall=fmt_num(row["wall_s"], 3),
                reasons=cell(row["reasons"]),
            )
        )
    lines.extend(["", "## Reject reasons", ""])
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
            "result: PASS means every requested shard has c1, c2, and c3 recorded as done. It does not invent a tokens/s or a GPU percent. Those stay not measured until the stage metrics file and nvidia-smi samples exist.",
            "",
        ]
    )
    return {
        "result": result,
        "passed": passed_total,
        "rejected": rejected_total,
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
    report = build(root, shards)
    out = Path(args.out) if args.out else root / "REPORT.md"
    assert_outside_repo(out.parent, repo)
    atomic_write(out, report["markdown"])
    print(
        f"result: {report['result']} passed={report['passed']} rejected={report['rejected']} report={out}"
    )
    return 0 if report["result"] == "PASS" else 1


def cmd_self_check(_args) -> int:
    with tempfile.TemporaryDirectory(prefix="cardgen-report-") as tmp:
        root = Path(tmp)
        card = {
            "id": "example-card",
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
        shard = root / "shards" / "000"
        shard.mkdir(parents=True)
        (shard / "example-card.json").write_text(json.dumps(card) + "\n", encoding="utf-8")
        (shard / "metrics.json").write_text("{}\n", encoding="utf-8")
        (root / "rejects").mkdir()
        (root / "rejects" / "000.jsonl").write_text(
            "\n".join(
                [
                    json.dumps({"id": "a", "reason": "span_not_in_source"}),
                    json.dumps({"id": "b", "reason": "wikipedia"}),
                ]
            )
            + "\n",
            encoding="utf-8",
        )
        (root / "metrics").mkdir()
        (root / "metrics" / "000-c2.json").write_text(
            json.dumps({"tokens_per_sec": 12.5, "status": "done"}) + "\n",
            encoding="utf-8",
        )
        (root / "metrics" / "000-c3.json").write_text(
            json.dumps({"passed": 1, "rejected": 2}) + "\n",
            encoding="utf-8",
        )
        (root / "telemetry").mkdir()
        (root / "telemetry" / "000-c2.csv").write_text(
            "unix_ms,util_gpu,mem_used_mib,power_w\n1,10,100,5\n2,30,300,15\n",
            encoding="utf-8",
        )
        (root / "sources").mkdir()
        (root / "sources" / "000.jsonl").write_text(
            json.dumps({"text": "A sentence from the source.", "licence": "CC BY 4.0"}) + "\n",
            encoding="utf-8",
        )
        for stage, wall in (("c1", 1.0), ("c2", 2.0), ("c3", 3.0)):
            state = load_state(root, "000")
            state.setdefault("stages", {})[stage] = {"status": "done", "exit": 0, "wall_s": wall}
            save_state(root, "000", state)
        report = build(root, ["000"])
        errors = []
        if report["result"] != "PASS":
            errors.append(f"result {report['result']}")
        if report["passed"] != 1:
            errors.append(f"passed {report['passed']}")
        if report["rejected"] != 2:
            errors.append(f"rejected {report['rejected']}")
        if report["rows"][0]["tokens_per_sec"] != 12.5:
            errors.append("tokens")
        if report["rows"][0]["gpu_mean"] != 20.0:
            errors.append(f"gpu {report['rows'][0]['gpu_mean']}")
        if report["rows"][0]["wall_s"] != 6.0:
            errors.append(f"wall {report['rows'][0]['wall_s']}")
        if "not measured" in report["markdown"] and "GPU util mean:" in report["markdown"]:
            # The measured shard must not be described as unmeasured in the GPU total line.
            for line in report["markdown"].splitlines():
                if line.startswith("- GPU util mean:") and "not measured" in line:
                    errors.append("gpu total not measured")
        empty = build(root, ["001"])
        if empty["rows"][0]["tokens_per_sec"] is not None:
            errors.append("empty shard invented tokens")
        if empty["result"] != "FAIL":
            errors.append("missing shard passed")
        if "not measured" not in empty["markdown"]:
            errors.append("missing shard should say not measured")
        restrictive = root / "sources" / "009.jsonl"
        restrictive.write_text(
            json.dumps({"text": "x", "licence": "CC-BY-NC"}) + "\n",
            encoding="utf-8",
        )
        # licence command on 000 is clean; 009 is restrictive
        info = scan_sources(restrictive)
        if info["restrictive"] != 1:
            errors.append("restrictive scan")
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
    write.set_defaults(func=cmd_write)

    check = sub.add_parser("self-check")
    check.set_defaults(func=cmd_self_check)

    args = parser.parse_args(argv)
    return args.func(args)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
