#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
# Copyright (c) 2026 Galion Labs
"""Check draft cards against the source passages they quote.

Exit 0: every card span is a byte slice of the sent passage prefix, and every
miss line answers exactly "I don't know."
Exit 1: a card or a miss line failed that check.
Exit 2: a path is missing or a file could not be read.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import sys
from pathlib import Path

MISS = "I don't know."
REQUIRED = (
    "id",
    "title",
    "section",
    "category",
    "summary",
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


def take_chars(text: str, count: int) -> str:
    return text[:count]


def iter_passages(row: dict, line_no: int) -> list[tuple[str, dict]]:
    """Flat passage lines and C1 topic lines (`galion-cardgen-source/1`)."""
    passages = row.get("passages")
    schema = row.get("schema")
    if schema == "galion-cardgen-source/1" or isinstance(passages, list):
        if str(row.get("status") or "ok") != "ok" or not isinstance(passages, list):
            return []
        topic_id = str(
            row.get("topic_id") or row.get("id") or row.get("passage_id") or f"line-{line_no}"
        )
        found = []
        for index, item in enumerate(passages):
            if not isinstance(item, dict):
                continue
            passage_id = str(item.get("passage_id") or item.get("id") or f"{topic_id}-{index}")
            found.append((passage_id, item))
        return found
    passage_id = str(row.get("passage_id") or row.get("id") or "")
    return [(passage_id, row)]


def load_passages(sources: Path) -> dict[tuple[str, str], dict]:
    found: dict[tuple[str, str], dict] = {}
    files = [sources] if sources.is_file() else sorted(sources.glob("*.jsonl"))
    if not files:
        raise SystemExit(2)
    for path in files:
        shard = path.stem
        for line_no, line in enumerate(path.read_text(encoding="utf-8-sig").splitlines(), 1):
            if not line.strip():
                continue
            try:
                row = json.loads(line)
            except json.JSONDecodeError as err:
                print(f"{path}:{line_no}: {err}", file=sys.stderr)
                raise SystemExit(1) from err
            if not isinstance(row, dict):
                print(f"{path}:{line_no}: expected an object", file=sys.stderr)
                raise SystemExit(1)
            for passage_id, item in iter_passages(row, line_no):
                text = item.get("text")
                if text is None:
                    text = item.get("passage", "")
                found[(shard, passage_id)] = {"text": str(text)}
    return found


def note_map(note: str) -> tuple[dict[str, str], list[tuple[int, int]]]:
    fields: dict[str, str] = {}
    spans: list[tuple[int, int]] = []
    for line in note.splitlines():
        key, _, value = line.partition("=")
        if key == "span":
            start, _, end = value.partition("-")
            if start.isdigit() and end.isdigit():
                spans.append((int(start), int(end)))
        elif key in {
            "passage_id",
            "passage_sha256",
            "sent_chars",
            "truncated",
            "span_unit",
            "licence",
            "source_class",
            "evidence",
        }:
            fields[key] = value
    return fields, spans


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sources", type=Path, required=True)
    parser.add_argument("--shards", type=Path, required=True)
    args = parser.parse_args()
    if not args.sources.exists() or not args.shards.exists():
        print("sources or shards path is missing", file=sys.stderr)
        return 2
    passages = load_passages(args.sources)
    cards = 0
    misses = 0
    failures = 0
    for shard_dir in sorted(path for path in args.shards.iterdir() if path.is_dir()):
        miss_path = shard_dir / "misses.jsonl"
        if miss_path.exists():
            for line_no, line in enumerate(miss_path.read_text(encoding="utf-8").splitlines(), 1):
                if not line.strip():
                    continue
                row = json.loads(line)
                misses += 1
                if row.get("answer") != MISS:
                    print(f"{miss_path}:{line_no}: answer is not the miss sentence", file=sys.stderr)
                    failures += 1
        for path in sorted(shard_dir.glob("*.json")):
            card = json.loads(path.read_text(encoding="utf-8"))
            cards += 1
            missing = [key for key in REQUIRED if key not in card]
            if missing or card.get("section") != "world" or path.stem != card.get("id"):
                print(f"{path}: schema shape failed {missing}", file=sys.stderr)
                failures += 1
                continue
            sources = card.get("sources") or []
            unsourced = "unsourced" in str(card.get("status", ""))
            if unsourced and (sources or card.get("evidence_strength") != "none"):
                print(f"{path}: unsourced card has sources or evidence", file=sys.stderr)
                failures += 1
                continue
            if not unsourced and not sources:
                print(f"{path}: sourced card has no sources", file=sys.stderr)
                failures += 1
                continue
            note = str(sources[0].get("note", "")) if sources else str(card.get("body", ""))
            fields, spans = note_map(note)
            passage_id = fields.get("passage_id", "")
            row = passages.get((shard_dir.name, passage_id))
            if row is None:
                print(f"{path}: passage {passage_id} not in sources", file=sys.stderr)
                failures += 1
                continue
            sent = int(fields.get("sent_chars", "0"))
            prefix = take_chars(row["text"], sent)
            digest = hashlib.sha256(prefix.encode("utf-8")).hexdigest()
            if digest != fields.get("passage_sha256"):
                print(f"{path}: passage sha256 does not match the sent prefix", file=sys.stderr)
                failures += 1
                continue
            raw = prefix.encode("utf-8")
            body = str(card.get("body", ""))
            if not spans:
                print(f"{path}: no span", file=sys.stderr)
                failures += 1
                continue
            for start, end in spans:
                piece = raw[start:end]
                try:
                    text = piece.decode("utf-8")
                except UnicodeDecodeError:
                    print(f"{path}: span {start}-{end} is not utf-8", file=sys.stderr)
                    failures += 1
                    continue
                if text not in body:
                    print(f"{path}: span {start}-{end} is not in the body", file=sys.stderr)
                    failures += 1
    print(f"checked cards={cards} misses={misses} failures={failures}")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
