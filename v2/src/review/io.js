"use strict";

// Local cardgen review. Reads GALION_CARDGEN_DIR. Never writes cards.
// Layout: <dir>/shards/<shard>/**/*.json, or <dir>/<shard>/**/*.json when
// there is no shards folder (the variable points at the shards folder).
// Quote: verbatim, verbatim_span, source_span (string or {text|start,end}),
// quote, span, source.verbatim, sources[].verbatim|span|quote.
// URL: source_url, url, source.url, span.url, sources[].url. http(s) only.
// Verdict: gate_verdict, verdict, gate (string or .verdict/.status/.ok), truth_gate.
// A sibling <file>.gate.json fills the verdict when the card has none.
// Decisions append to <dir>/review-decisions.jsonl. One JSON object per line.

const fs = require("fs");
const path = require("path");

const SKIP_DIR = new Set(["node_modules", ".git"]);
const SKIP_FILE = new Set(["shard.json", "manifest.json", "index.json", "catalog.json"]);
const MAX_CARDS = 5000;
const MAX_BYTES = 1_000_000;
const MAX_DEPTH = 6;
const MAX_QUOTE = 12000;
const MAX_BODY = 12000;
const DECISIONS = "review-decisions.jsonl";
const MAX_DECISIONS = 5_000_000;

function asText(value) {
  if (typeof value !== "string") return "";
  return value.replace(/\u0000/g, "").trim();
}

function clip(value, max) {
  const text = asText(value);
  if (text.length <= max) return { text, cut: false };
  return { text: text.slice(0, max), cut: true };
}

function httpUrl(value) {
  if (typeof value !== "string" || value.length > 2000) return "";
  let url;
  try {
    url = new URL(value);
  } catch {
    return "";
  }
  if (url.protocol !== "http:" && url.protocol !== "https:") return "";
  if (url.username || url.password) return "";
  return url.href;
}

function blank(error, dirSet) {
  return {
    dirSet: Boolean(dirSet),
    readable: false,
    error: error || "",
    note: "",
    shards: [],
    cards: [],
    decisions: {},
  };
}

function resolveDir(dirRaw) {
  const dir = String(dirRaw || "").trim();
  if (!dir) return { error: "GALION_CARDGEN_DIR is unset.", dirSet: false };
  let root;
  try {
    root = fs.realpathSync(dir);
  } catch (err) {
    const code = err && err.code;
    if (code === "ENOENT") return { error: "That folder is not there.", dirSet: true };
    return { error: "That folder cannot be read (" + (code || "error") + ").", dirSet: true };
  }
  let st;
  try {
    st = fs.statSync(root);
  } catch (err) {
    return { error: "That folder cannot be read (" + (err.code || "error") + ").", dirSet: true };
  }
  if (!st.isDirectory()) return { error: "That path is not a folder.", dirSet: true };
  if (root === path.parse(root).root) {
    return { error: "That folder is the disk root. Point GALION_CARDGEN_DIR at the card folder.", dirSet: true };
  }
  let repo;
  try {
    repo = fs.realpathSync(path.resolve(__dirname, "../../.."));
  } catch {
    return { error: "Cannot see the repository, so this folder was left unread.", dirSet: true };
  }
  const rel = path.relative(repo, root);
  const outside = rel.startsWith(".." + path.sep) || rel === "..";
  if (!outside) {
    return {
      error: "That folder is inside the repository. Point GALION_CARDGEN_DIR outside it.",
      dirSet: true,
    };
  }
  return { root, dirSet: true };
}

function relTo(root, file) {
  const rel = path.relative(root, file);
  if (!rel || rel.startsWith("..") || path.isAbsolute(rel)) return "";
  return rel.split(path.sep).join("/");
}

function objectQuote(value) {
  if (!value || typeof value !== "object" || Array.isArray(value)) return "";
  return asText(value.text || value.verbatim || value.quote);
}

function pickQuote(card) {
  for (const key of ["verbatim", "verbatim_span", "span_text", "quote"]) {
    const text = asText(card[key]);
    if (text) return text;
  }
  if (typeof card.source_span === "string") {
    const text = asText(card.source_span);
    if (text) return text;
  }
  const fromSpan = objectQuote(card.span) || objectQuote(card.source_span);
  if (fromSpan) return fromSpan;
  if (typeof card.span === "string") {
    const text = asText(card.span);
    if (text) return text;
  }
  const sliced = sliceSpan(card);
  if (sliced) return sliced;
  const source = card.source;
  if (source && typeof source === "object") {
    const text = asText(source.verbatim || source.span || source.quote);
    if (text) return text;
  }
  if (Array.isArray(card.sources)) {
    for (const item of card.sources) {
      if (!item || typeof item !== "object") continue;
      const text = asText(item.verbatim || item.span || item.quote);
      if (text) return text;
    }
  }
  return "";
}

function sliceSpan(card) {
  const span = card.span && typeof card.span === "object" ? card.span : card.source_span;
  if (!span || typeof span !== "object" || Array.isArray(span)) return "";
  const start = span.start ?? span.begin;
  const end = span.end;
  if (!Number.isInteger(start) || !Number.isInteger(end)) return "";
  if (start < 0 || end < start || end - start > MAX_QUOTE) return "";
  const raw =
    typeof card.source_text === "string"
      ? card.source_text
      : typeof card.text === "string"
        ? card.text
        : typeof card.body === "string"
          ? card.body
          : "";
  if (end > raw.length) return "";
  return raw.slice(start, end).trim();
}

function pickUrl(card) {
  const found = [];
  found.push(card.source_url, card.url);
  if (card.source && typeof card.source === "object") found.push(card.source.url);
  if (card.span && typeof card.span === "object") found.push(card.span.url);
  for (const value of found) {
    const url = httpUrl(value);
    if (url) return url;
  }
  if (Array.isArray(card.sources)) {
    for (const item of card.sources) {
      if (!item || typeof item !== "object") continue;
      const url = httpUrl(item.url);
      if (url) return url;
    }
  }
  return "";
}

function pickVerdict(card) {
  const direct = asText(card.gate_verdict) || asText(card.verdict);
  if (direct) return direct;
  const gate = card.gate || card.truth_gate;
  if (typeof gate === "string") return asText(gate);
  if (gate && typeof gate === "object") {
    const named = asText(gate.verdict) || asText(gate.status);
    if (named) return named;
    if (gate.ok === true) return "pass";
    if (gate.ok === false) return "fail";
  }
  return "";
}

function gateDetail(card) {
  const gate = card.gate || card.truth_gate;
  if (!gate || typeof gate !== "object" || Array.isArray(gate)) return null;
  let copy;
  try {
    copy = JSON.parse(JSON.stringify(gate));
  } catch {
    return null;
  }
  if (JSON.stringify(copy).length > 4000) return { note: "Gate detail was shortened for this page." };
  return copy;
}

function looksLikeCard(value) {
  if (!value || typeof value !== "object" || Array.isArray(value)) return false;
  const keys = [
    "id", "title", "verbatim", "verbatim_span", "source_span", "quote",
    "source_url", "sources", "body", "summary", "gate", "gate_verdict",
    "verdict", "truth_gate", "span", "source",
  ];
  return keys.some((key) => value[key] != null && value[key] !== "");
}

function extraSources(card, primary) {
  if (!Array.isArray(card.sources)) return [];
  const out = [];
  for (const item of card.sources) {
    if (!item || typeof item !== "object") continue;
    const url = httpUrl(item.url);
    if (!url || url === primary) continue;
    out.push({ url, title: asText(item.title).slice(0, 200) });
    if (out.length >= 8) break;
  }
  return out;
}

function metaOf(card) {
  const meta = {};
  for (const key of ["claim_type", "status", "evidence_strength", "said_by", "as_of_date"]) {
    const text = asText(card[key]).slice(0, 300);
    if (text) meta[key] = text;
  }
  return meta;
}

function readJson(file) {
  let st;
  try {
    st = fs.lstatSync(file);
  } catch (err) {
    return { error: err.code || "error" };
  }
  if (!st.isFile() || st.isSymbolicLink()) return { skip: true };
  if (st.size > MAX_BYTES) return { big: true };
  try {
    return { value: JSON.parse(fs.readFileSync(file, "utf8").replace(/^\uFEFF/, "")) };
  } catch {
    return { bad: true };
  }
}

function addCard(root, file, shard, fileName, out, seen) {
  const rel = relTo(root, file);
  if (!rel) return;
  const base = fileName.replace(/\.json$/i, "").slice(0, 200) || "card";
  const read = readJson(file);
  if (read.skip || read.error) return;
  if (read.big || read.bad || (read.value && !looksLikeCard(read.value))) {
    if (read.value && !looksLikeCard(read.value)) return;
    const id = dedupe(seen, shard, base);
    out.cards.push({
      id,
      title: base,
      shard,
      file: rel,
      url: "",
      quote: "",
      quoteCut: false,
      verdict: "",
      summary: "",
      body: "",
      bodyCut: false,
      gate: null,
      sources: [],
      meta: {},
      note: read.big ? "This file is over 1 MB, so it was not opened." : "This file is not valid JSON.",
    });
    return;
  }
  const card = read.value;
  let verdict = pickVerdict(card);
  let gate = gateDetail(card);
  if (!verdict) {
    const side = readJson(file.replace(/\.json$/i, ".gate.json"));
    if (side.value && typeof side.value === "object") {
      verdict = pickVerdict({ gate: side.value, verdict: side.value.verdict });
      if (!gate) gate = gateDetail({ gate: side.value });
    }
  }
  const quote = clip(pickQuote(card), MAX_QUOTE);
  const body = clip(card.body, MAX_BODY);
  const id = dedupe(seen, shard, cardId(card, base));
  const url = pickUrl(card);
  out.cards.push({
    id,
    title: asText(card.title).slice(0, 300) || id,
    shard,
    file: rel,
    url,
    quote: quote.text,
    quoteCut: quote.cut,
    verdict,
    summary: asText(card.summary).slice(0, 600),
    body: body.text,
    bodyCut: body.cut,
    gate,
    sources: extraSources(card, url),
    meta: metaOf(card),
    note: "",
  });
}

function cardId(card, fallback) {
  const id = asText(card.id);
  if (!id || /[\r\n\u001f]/.test(id) || id.length > 300) return fallback;
  return id;
}

function dedupe(seen, shard, id) {
  let next = id;
  let n = 2;
  while (seen.has(shard + "\u001f" + next)) {
    next = (id + "--" + n).slice(0, 300);
    n += 1;
  }
  seen.add(shard + "\u001f" + next);
  return next;
}

function walk(root, dir, shard, depth, out, seen) {
  if (out.cards.length >= MAX_CARDS) {
    out.note = "Stopped after 5000 cards.";
    return;
  }
  if (depth > MAX_DEPTH) {
    out.note = "Stopped at folders nested deeper than 6.";
    return;
  }
  let entries;
  try {
    entries = fs.readdirSync(dir, { withFileTypes: true });
  } catch {
    return;
  }
  entries.sort((a, b) => a.name.localeCompare(b.name));
  for (const ent of entries) {
    if (!ent.name || ent.name.startsWith(".")) continue;
    if (ent.name.includes("/") || ent.name.includes("\\")) continue;
    const full = path.join(dir, ent.name);
    if (ent.isSymbolicLink()) continue;
    if (ent.isDirectory()) {
      if (!SKIP_DIR.has(ent.name)) walk(root, full, shard, depth + 1, out, seen);
      continue;
    }
    if (!ent.isFile() || !ent.name.endsWith(".json") || ent.name.endsWith(".gate.json")) continue;
    if (SKIP_FILE.has(ent.name)) continue;
    addCard(root, full, shard, ent.name, out, seen);
    if (out.cards.length >= MAX_CARDS) {
      out.note = "Stopped after 5000 cards.";
      return;
    }
  }
}

function readDecisions(root) {
  const dest = path.join(root, DECISIONS);
  let st;
  try {
    st = fs.lstatSync(dest);
  } catch {
    return { map: {}, note: "" };
  }
  if (st.isSymbolicLink() || !st.isFile()) return { map: {}, note: "" };
  if (st.size > MAX_DECISIONS) {
    return { map: {}, note: "The decision file is over 5 MB, so it was not loaded." };
  }
  let raw = "";
  try {
    raw = fs.readFileSync(dest, "utf8");
  } catch {
    return { map: {}, note: "The decision file could not be read." };
  }
  const map = {};
  for (const line of raw.split("\n")) {
    const trimmed = line.trim();
    if (!trimmed) continue;
    let row;
    try {
      row = JSON.parse(trimmed);
    } catch {
      continue;
    }
    if (!row || typeof row.shard !== "string" || typeof row.card !== "string") continue;
    if (row.decision !== "approve" && row.decision !== "reject") continue;
    if (row.shard.length > 300 || row.card.length > 300) continue;
    map[row.shard + "\u001f" + row.card] = row.decision;
  }
  return { map, note: "" };
}

function loadPublic(dirRaw) {
  const resolved = resolveDir(dirRaw);
  if (!resolved.root) return blank(resolved.error, resolved.dirSet);
  const root = resolved.root;
  const shardsDir = path.join(root, "shards");
  let base = root;
  try {
    if (fs.statSync(shardsDir).isDirectory()) base = shardsDir;
  } catch {
    // The variable already points at the shards folder.
  }
  const out = { cards: [], note: "" };
  const seen = new Set();
  let entries = [];
  try {
    entries = fs.readdirSync(base, { withFileTypes: true });
  } catch (err) {
    return blank("That folder cannot be read (" + (err.code || "error") + ").", true);
  }
  entries.sort((a, b) => a.name.localeCompare(b.name));
  let shardsSeen = 0;
  for (const ent of entries) {
    if (!ent.isDirectory() || ent.isSymbolicLink()) continue;
    if (!ent.name || ent.name.startsWith(".") || SKIP_DIR.has(ent.name)) continue;
    if (ent.name.includes("/") || ent.name.includes("\\")) continue;
    shardsSeen += 1;
    if (shardsSeen > 500) {
      out.note = "Stopped after 500 shard folders.";
      break;
    }
    walk(root, path.join(base, ent.name), ent.name, 1, out, seen);
  }
  const counts = new Map();
  for (const card of out.cards) counts.set(card.shard, (counts.get(card.shard) || 0) + 1);
  const shards = [...counts.keys()].sort((a, b) => a.localeCompare(b)).map((id) => ({
    id,
    count: counts.get(id),
  }));
  const decisions = readDecisions(root);
  const note = [out.note, decisions.note].filter(Boolean).join(" ");
  return {
    dirSet: true,
    readable: true,
    error: "",
    note,
    shards,
    cards: out.cards,
    decisions: decisions.map,
  };
}

function decisionPath(root) {
  const dest = path.join(root, DECISIONS);
  if (path.relative(root, dest) !== DECISIONS) return "";
  return dest;
}

function appendDecision(dirRaw, input) {
  const review = loadPublic(dirRaw);
  if (!review.readable) return { ok: false, status: 400, error: review.error || "Nothing to review." };
  const decision = input && input.decision;
  if (decision !== "approve" && decision !== "reject") {
    return { ok: false, status: 400, error: "Decision must be approve or reject." };
  }
  const shard = input && typeof input.shard === "string" ? input.shard : "";
  const card = input && typeof input.card === "string" ? input.card : "";
  if (!review.cards.some((item) => item.shard === shard && item.id === card)) {
    return { ok: false, status: 404, error: "That card is not in the folder." };
  }
  const resolved = resolveDir(dirRaw);
  const dest = resolved.root ? decisionPath(resolved.root) : "";
  if (!dest) return { ok: false, status: 400, error: "Could not place the decision file." };
  const line = JSON.stringify({
    shard,
    card,
    decision,
    at: new Date().toISOString(),
  }) + "\n";
  const flags = fs.constants.O_WRONLY | fs.constants.O_APPEND | fs.constants.O_CREAT;
  const nofollow = fs.constants.O_NOFOLLOW || 0;
  let fd;
  try {
    fd = fs.openSync(dest, flags | nofollow, 0o644);
    fs.writeSync(fd, line);
  } catch (err) {
    const code = err && err.code;
    if (code === "ELOOP") {
      return { ok: false, status: 400, error: "The decision file is a link. It was not followed." };
    }
    return { ok: false, status: 500, error: "Could not write the decision file (" + (code || "error") + ")." };
  } finally {
    if (fd !== undefined) {
      try { fs.closeSync(fd); } catch { /* the write already finished or failed */ }
    }
  }
  return { ok: true, status: 200, shard, card, decision };
}

module.exports = { loadPublic, appendDecision };
