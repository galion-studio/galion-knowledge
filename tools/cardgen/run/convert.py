#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
# Copyright (c) 2026 Galion Labs
"""Turn C2's bare cards into the draft files C3 reads.

C2 writes a Knowledge V2 card. The quote offsets live in sources[].note
(`span=START-END`, UTF-8 bytes into the passage prefix it hashed). C3 reads
`{card, claims, stored_sources, views}` and a source file whose sha256 is the
hash of those bytes. This step builds both from the note and from C1's
passages. Python standard library only. It does not listen and it does not
write v2/data/cards.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import sys
from pathlib import Path

MAX_CHARS = 6000

CARD_KEYS = (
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
    "aliases",
    "tags",
    "read_time_min",
    "legacy",
    "history",
)
SOURCE_KEYS = ("title", "url", "author", "date", "accessed", "note")

# C1 stores these tokens. C3's licence check does not recognise the short
# forms, but they are the same open grants. The original token stays in the
# source note on the card.
LICENCE_FOR_GATE = {
    "us-pd": "U.S. government work",
    "public_use_permitted": "public domain",
    "gov_public_use_permitted": "public domain",
}


def sha256_hex(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def newline_norm(text: str) -> str:
    return text.replace("\r\n", "\n").replace("\r", "\n")


def take_chars(text: str, limit: int) -> str:
    if len(text) <= limit:
        return text
    return text[:limit]


def prefix_of(text: str) -> str:
    return take_chars(newline_norm(text), MAX_CHARS)


def parse_note(note: str) -> dict:
    info = {"spans": [], "passage_id": "", "sha256": "", "licence": ""}
    for line in note.splitlines():
        if line.startswith("span=") and "-" in line[5:]:
            start_s, end_s = line[5:].split("-", 1)
            try:
                info["spans"].append((int(start_s), int(end_s)))
            except ValueError:
                continue
        elif line.startswith("passage_id="):
            info["passage_id"] = line.split("=", 1)[1].strip()
        elif line.startswith("passage_sha256="):
            info["sha256"] = line.split("=", 1)[1].strip().lower()
        elif line.startswith("licence=") or line.startswith("license="):
            info["licence"] = line.split("=", 1)[1].strip()
    return info


def gate_licence(raw: str) -> str:
    key = raw.strip().lower()
    mapped = LICENCE_FOR_GATE.get(key) or LICENCE_FOR_GATE.get(key.replace("-", "_"))
    return mapped or raw.strip()


def load_passages(path: Path) -> list[dict]:
    if not path.is_file():
        return []
    found = []
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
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
        if isinstance(nested, list) and nested:
            topic = str(obj.get("topic_id") or obj.get("id") or "")
            for index, passage in enumerate(nested):
                if isinstance(passage, dict):
                    found.append(normalise_passage(passage, topic, index, obj))
            continue
        text = obj.get("text") or obj.get("passage") or ""
        if isinstance(text, str) and text:
            found.append(normalise_passage(obj, str(obj.get("passage_id") or obj.get("id") or ""), 0, obj))
    return found


def normalise_passage(passage: dict, topic: str, index: int, parent: dict) -> dict:
    text = passage.get("text") or passage.get("passage") or ""
    if not isinstance(text, str):
        text = ""
    prefix = prefix_of(text)
    raw = hashlib.sha256(text.encode("utf-8")).hexdigest() if text else ""
    return {
        "id": str(passage.get("passage_id") or passage.get("id") or (f"{topic}-{index}" if topic else "")),
        "topic_id": topic,
        "text": text,
        "prefix": prefix,
        "prefix_sha256": sha256_hex(prefix.encode("utf-8")) if prefix else "",
        "raw_sha256": raw,
        "title": str(passage.get("source_title") or passage.get("title") or parent.get("title") or ""),
        "url": str(passage.get("url") or ""),
        "author": str(passage.get("author") or ""),
        "date": str(passage.get("date") or ""),
        "accessed": str(passage.get("accessed") or passage.get("retrieved") or ""),
        "licence": str(passage.get("licence") or passage.get("license") or ""),
    }


def first_source(card: dict) -> dict:
    sources = card.get("sources")
    if isinstance(sources, list) and sources and isinstance(sources[0], dict):
        return sources[0]
    return {}


def choose_passage(passages: list[dict], info: dict, quotes: list[str]) -> dict | None:
    wanted = info.get("sha256") or ""
    if wanted:
        for passage in passages:
            if passage["prefix_sha256"] == wanted or passage["raw_sha256"] == wanted:
                return passage
    ident = info.get("passage_id") or ""
    if ident:
        for passage in passages:
            if passage["id"] == ident or passage["topic_id"] == ident:
                return passage
    for quote in quotes:
        needle = quote.strip()
        if len(needle) < 12:
            continue
        for passage in passages:
            if needle in passage["prefix"] or needle in passage["text"]:
                return passage
    return None


def blockquotes(body: str) -> list[str]:
    paragraphs: list[list[str]] = []
    current: list[str] = []
    for line in body.splitlines():
        if line.startswith("> "):
            current.append(line[2:])
        elif line == ">":
            current.append("")
        elif current:
            paragraphs.append(current)
            current = []
    if current:
        paragraphs.append(current)
    return ["\n".join(lines).strip("\n") for lines in paragraphs if any(line.strip() for line in lines)]


def slices_from_note(prefix: str, spans: list[tuple[int, int]]) -> list[tuple[int, int, str]]:
    out = []
    data = prefix.encode("utf-8")
    for start, end in spans:
        if start < 0 or end <= start or end > len(data):
            continue
        piece = data[start:end]
        try:
            text = piece.decode("utf-8")
        except UnicodeDecodeError:
            continue
        if text:
            out.append((start, end, text))
    return out


def slices_from_quotes(prefix: str, quotes: list[str]) -> list[tuple[int, int, str]]:
    out = []
    raw = prefix.encode("utf-8")
    for quote in quotes:
        needle = quote.encode("utf-8")
        if not needle:
            continue
        at = raw.find(needle)
        if at < 0:
            continue
        out.append((at, at + len(needle), quote))
    return out


def in_card(card: dict, text: str) -> bool:
    hay = f"{card.get('summary', '')}\n{card.get('body', '')}"
    return " ".join(text.split()) in " ".join(hay.split())


def slim_card(card: dict) -> dict:
    out = {}
    for key in CARD_KEYS:
        if key in card:
            out[key] = card[key]
    sources = out.get("sources")
    if isinstance(sources, list):
        cleaned = []
        for source in sources:
            if not isinstance(source, dict):
                continue
            cleaned.append({key: source[key] for key in SOURCE_KEYS if key in source})
        out["sources"] = cleaned
    return out


def accessed_day(value: str) -> str:
    text = value.strip()
    if len(text) >= 10 and text[4] == "-" and text[7] == "-":
        day = text[:10]
        if day[0:4].isdigit() and day[5:7].isdigit() and day[8:10].isdigit():
            return day
    return text


def build_envelope(card: dict, passage: dict, info: dict) -> tuple[dict, str]:
    prefix = passage["prefix"]
    spans = slices_from_note(prefix, info["spans"])
    if not spans:
        spans = slices_from_quotes(prefix, blockquotes(str(card.get("body") or "")))
    if not spans:
        raise ValueError("no span offsets matched the passage text")
    source = first_source(card)
    licence = gate_licence(passage["licence"] or info["licence"] or "")
    file_bytes = prefix.encode("utf-8")
    digest = sha256_hex(file_bytes)
    source_id = "s1"
    claims = []
    for start, end, text in spans:
        if not in_card(card, text):
            continue
        claims.append(
            {
                "text": text,
                "span": text,
                "source_id": source_id,
                "byte_start": start,
                "byte_end": end,
            }
        )
    views = []
    contested = card.get("contested_views") if card.get("claim_type") == "contested" else []
    if isinstance(contested, list) and len(contested) >= 2 and len(spans) >= 2:
        claims = []
        for view, (start, end, text) in zip(contested, spans):
            if not isinstance(view, dict):
                continue
            summary = str(view.get("summary") or "").strip()
            label = str(view.get("label") or "").strip()
            status = str(view.get("status") or card.get("status") or "").strip()
            if not summary or not label or not status:
                continue
            views.append(
                {
                    "label": label,
                    "summary": summary,
                    "status": status,
                    "source_id": source_id,
                    "span": text,
                    "byte_start": start,
                    "byte_end": end,
                }
            )
    if not claims and not views:
        raise ValueError("quoted spans are not in the card body")
    stored = {
        "source_id": source_id,
        "path": "",
        "sha256": digest,
        "title": str(source.get("title") or passage["title"] or "Untitled source"),
        "url": str(source.get("url") or passage["url"] or ""),
        "author": str(source.get("author") or passage["author"] or ""),
        "date": str(source.get("date") or passage["date"] or ""),
        "accessed": accessed_day(str(source.get("accessed") or passage["accessed"] or "")),
        "licence": licence,
    }
    envelope = {
        "card": slim_card(card),
        "claims": claims,
        "stored_sources": [stored],
        "views": views,
    }
    return envelope, prefix


def convert_shard(sources: Path, cards: Path, stored_root: Path, out_dir: Path, shard: str) -> tuple[int, int]:
    passages = load_passages(sources)
    out_dir.mkdir(parents=True, exist_ok=True)
    marker = out_dir / ".empty"
    if marker.exists():
        marker.unlink()
    card_files = []
    if cards.is_dir():
        card_files = sorted(
            path
            for path in cards.glob("*.json")
            if path.name not in {"metrics.json", "misses.json"} and not path.name.startswith("metrics")
        )
    if not card_files:
        marker.write_text("no bare cards\n", encoding="utf-8")
        return 0, 0
    converted = 0
    failed = 0
    errors = []
    for path in card_files:
        try:
            card = json.loads(path.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError) as err:
            failed += 1
            errors.append(f"{path.name}: {err}")
            continue
        if not isinstance(card, dict) or not isinstance(card.get("id"), str):
            failed += 1
            errors.append(f"{path.name}: not a card object")
            continue
        note = str(first_source(card).get("note") or "")
        info = parse_note(note)
        passage = choose_passage(passages, info, blockquotes(str(card.get("body") or "")))
        if passage is None:
            failed += 1
            errors.append(f"{card.get('id')}: passage not found in {sources.name}")
            continue
        try:
            envelope, prefix = build_envelope(card, passage, info)
        except ValueError as err:
            failed += 1
            errors.append(f"{card.get('id')}: {err}")
            continue
        digest = envelope["stored_sources"][0]["sha256"]
        rel = f"{shard}/{digest[:16]}.txt"
        envelope["stored_sources"][0]["path"] = rel
        dest = stored_root / rel
        dest.parent.mkdir(parents=True, exist_ok=True)
        data = prefix.encode("utf-8")
        if sha256_hex(data) != digest:
            failed += 1
            errors.append(f"{card.get('id')}: sha256 changed while writing")
            continue
        dest.write_bytes(data)
        target = out_dir / f"{card['id']}.json"
        target.write_text(json.dumps(envelope, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        converted += 1
    if errors:
        (out_dir / "convert-errors.txt").write_text("\n".join(errors) + "\n", encoding="utf-8")
    elif (out_dir / "convert-errors.txt").exists():
        (out_dir / "convert-errors.txt").unlink()
    return converted, failed


def outside_repo(path: Path, repo: Path | None) -> bool:
    if repo is None:
        return True
    resolved = path.resolve() if path.exists() else path
    root = repo.resolve() if repo.exists() else repo
    text = str(resolved)
    repo_text = str(root)
    return text != repo_text and not text.startswith(repo_text + "/")


def cmd_convert(args) -> int:
    repo = Path(args.repo) if args.repo else None
    for label, raw in (("stored", args.stored_root), ("out", args.out)):
        if not outside_repo(Path(raw), repo):
            print(f"refusing to write {label} inside the git repo", file=sys.stderr)
            return 2
    converted, failed = convert_shard(
        Path(args.sources),
        Path(args.cards),
        Path(args.stored_root),
        Path(args.out),
        args.shard,
    )
    print(f"converted={converted} failed={failed}")
    if failed:
        return 1
    return 0


def cmd_self_check(_args) -> int:
    import tempfile

    sentence = "The laboratory scale showed 12 grams for the brass weight."
    extra = " A later sentence is not the claim."
    text = sentence + extra
    prefix = prefix_of(text)
    start = 0
    end = len(sentence.encode("utf-8"))
    note = "\n".join(
        [
            "passage_id=scale-note",
            f"passage_sha256={sha256_hex(prefix.encode('utf-8'))}",
            "span_unit=utf8_bytes",
            f"span={start}-{end}",
            "licence=CC-BY-4.0",
        ]
    )
    body = sentence + "\n\nSource record: NIST.\n\n> " + sentence + "\n" + note + "\n"
    card = {
        "id": "brass-weight",
        "title": "Brass weight",
        "section": "world",
        "category": "science",
        "summary": sentence,
        "body": body,
        "claim_type": "fact",
        "sources": [
            {
                "title": "Laboratory note",
                "url": "https://www.nist.gov/brass",
                "author": "NIST",
                "date": "2020",
                "accessed": "2026-11-28",
                "note": note,
            }
        ],
        "evidence_strength": "weak",
        "said_by": "NIST",
        "as_of_date": "2020",
        "status": "sourced - needs review",
        "contested_views": [],
        "related": [],
        "tags": ["cardgen"],
    }
    with tempfile.TemporaryDirectory(prefix="cardgen-convert-") as tmp:
        root = Path(tmp)
        source = root / "001.jsonl"
        line = {
            "schema": "galion-cardgen-source/1",
            "topic_id": "scale-note",
            "status": "ok",
            "passages": [
                {
                    "text": text,
                    "url": "https://www.nist.gov/brass",
                    "source_title": "Laboratory note",
                    "author": "NIST",
                    "date": "2020",
                    "licence": "CC-BY-4.0",
                    "licence_url": "",
                    "retrieved": "2026-11-28",
                }
            ],
        }
        source.write_text(json.dumps(line) + "\n", encoding="utf-8")
        cards = root / "cards"
        cards.mkdir()
        (cards / "brass-weight.json").write_text(json.dumps(card) + "\n", encoding="utf-8")
        stored = root / "stored"
        out = root / "out"
        converted, failed = convert_shard(source, cards, stored, out, "001")
        errors = []
        if converted != 1 or failed != 0:
            errors.append(f"counts {converted} {failed}")
        envelope = json.loads((out / "brass-weight.json").read_text(encoding="utf-8"))
        stored_row = envelope["stored_sources"][0]
        file_bytes = (stored / stored_row["path"]).read_bytes()
        if sha256_hex(file_bytes) != stored_row["sha256"]:
            errors.append("sha256")
        claim = envelope["claims"][0]
        if file_bytes[claim["byte_start"] : claim["byte_end"]].decode("utf-8") != sentence:
            errors.append("span")
        if claim["text"] != sentence:
            errors.append("claim")
        if envelope["stored_sources"][0]["licence"] != "CC-BY-4.0":
            errors.append("licence")
        if errors:
            print("self-check FAIL " + "; ".join(errors))
            return 1
    print("self-check PASS")
    return 0


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="Build C3 draft envelopes from C2 cards")
    sub = parser.add_subparsers(dest="cmd", required=True)
    run = sub.add_parser("convert")
    run.add_argument("--shard", required=True)
    run.add_argument("--sources", required=True)
    run.add_argument("--cards", required=True)
    run.add_argument("--stored-root", required=True)
    run.add_argument("--out", required=True)
    run.add_argument("--repo", default="")
    run.set_defaults(func=cmd_convert)
    check = sub.add_parser("self-check")
    check.set_defaults(func=cmd_self_check)
    args = parser.parse_args(argv)
    return args.func(args)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
