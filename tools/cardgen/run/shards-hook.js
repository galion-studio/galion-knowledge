#!/usr/bin/env node
"use strict";
// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Galion Labs
//
// Read-only view of generated Knowledge V2 cards.
// Set GALION_KNOWLEDGE_SHARDS to the new shards folder
// (default location on the laptop: /mnt/g/galion/knowledge-gen/shards).
// This file never writes v2/data/cards, v2/shards, or GALION_HORBM_KNOWLEDGE.
// It does not listen on a port.

const fs = require("fs");
const path = require("path");

const CLAIMS = new Set(["fact", "interpretation", "opinion", "contested"]);
const STRENGTH = new Set(["none", "weak", "moderate", "strong"]);
const REQUIRED = [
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
];
const SKIP = new Set(["metrics.json", "stage.json", "shard.json", "manifest.json", "index.json"]);

function repoRoot() {
  return path.resolve(__dirname, "..", "..", "..");
}

function real(target) {
  try {
    return fs.realpathSync(target);
  } catch (_err) {
    return path.resolve(target);
  }
}

function inside(child, parent) {
  if (!parent) return false;
  const c = real(child);
  const p = real(parent);
  return c === p || c.startsWith(p + path.sep);
}

function shardsRoot() {
  return process.env.GALION_KNOWLEDGE_SHARDS || process.env.GALION_CARDGEN_SHARDS || "";
}

function protectedParents() {
  const repo = repoRoot();
  const list = [
    path.join(repo, "v2", "data", "cards"),
    path.join(repo, "v2", "data"),
    path.join(repo, "v2", "shards"),
    repo,
  ];
  if (process.env.GALION_HORBM_KNOWLEDGE) list.push(process.env.GALION_HORBM_KNOWLEDGE);
  return list;
}

function guard(target) {
  for (const parent of protectedParents()) {
    if (inside(target, parent)) {
      return `refusing ${target}: it sits inside ${parent}`;
    }
  }
  return "";
}

function isCard(obj) {
  if (!obj || typeof obj !== "object" || Array.isArray(obj)) return false;
  for (const key of REQUIRED) {
    if (!(key in obj)) return false;
  }
  if (!CLAIMS.has(obj.claim_type)) return false;
  if (!STRENGTH.has(obj.evidence_strength)) return false;
  if (!Array.isArray(obj.sources)) return false;
  if (typeof obj.id !== "string" || !obj.id) return false;
  return true;
}

function cardFiles(dir) {
  if (!fs.existsSync(dir) || !fs.statSync(dir).isDirectory()) return [];
  const folders = [dir];
  const nested = path.join(dir, "cards");
  if (fs.existsSync(nested) && fs.statSync(nested).isDirectory()) folders.push(nested);
  const found = [];
  for (const folder of folders) {
    for (const name of fs.readdirSync(folder)) {
      if (!name.endsWith(".json") || SKIP.has(name) || name.startsWith("metrics")) continue;
      found.push(path.join(folder, name));
    }
  }
  found.sort();
  return found;
}

const SKIP_DIRS = new Set([
  "rejects",
  "drafts",
  "sources",
  "envelopes",
  "stored",
  "models",
  "cache",
  "state",
  "log",
  "metrics",
  "telemetry",
]);

function shardLabel(file, root) {
  const rel = path.relative(root, file);
  const parts = rel.split(path.sep);
  for (let i = parts.length - 2; i >= 0; i -= 1) {
    if (/^[0-9]{3}$/.test(parts[i])) return parts[i];
  }
  return path.basename(root);
}

function walkCards(dir, root, out, depth) {
  if (depth > 5 || !fs.existsSync(dir)) return;
  let names;
  try {
    names = fs.readdirSync(dir);
  } catch (_err) {
    return;
  }
  for (const name of names) {
    if (SKIP_DIRS.has(name)) continue;
    const full = path.join(dir, name);
    let stat;
    try {
      stat = fs.statSync(full);
    } catch (_err) {
      continue;
    }
    if (stat.isDirectory()) {
      walkCards(full, root, out, depth + 1);
      continue;
    }
    if (!name.endsWith(".json") || SKIP.has(name) || name.startsWith("metrics")) continue;
    const relParts = path.relative(root, full).split(path.sep);
    const rootIsShards = path.basename(root) === "shards";
    if (!rootIsShards && !relParts.includes("shards")) continue;
    if (relParts.includes("rejects") || relParts.includes("drafts")) continue;
    out.push(full);
  }
}

function load() {
  const root = shardsRoot();
  if (!root) return [];
  const problem = guard(root);
  if (problem) {
    const error = new Error(problem);
    error.code = "PROTECTED";
    throw error;
  }
  if (!fs.existsSync(root)) return [];
  const files = [];
  walkCards(root, root, files, 0);
  files.sort();
  const cards = [];
  for (const file of files) {
    let parsed;
    try {
      parsed = JSON.parse(fs.readFileSync(file, "utf8"));
    } catch (_err) {
      continue;
    }
    if (!isCard(parsed)) continue;
    const fileReal = real(file);
    if (protectedParents().some((parent) => inside(fileReal, parent))) continue;
    cards.push({ shard: shardLabel(file, root), file: file, card: parsed });
  }
  return cards;
}

function check() {
  const root = shardsRoot();
  if (!root) {
    process.stderr.write(
      "set GALION_KNOWLEDGE_SHARDS to the generated shards folder (for example /mnt/g/galion/knowledge-gen/shards)\n"
    );
    return 2;
  }
  const problem = guard(root);
  if (problem) {
    process.stderr.write(problem + "\n");
    return 2;
  }
  if (!fs.existsSync(root) || !fs.statSync(root).isDirectory()) {
    process.stderr.write(`shards folder is missing: ${root}\n`);
    return 1;
  }
  const cards = load();
  process.stdout.write(`ok shards=${real(root)} cards=${cards.length}\n`);
  return 0;
}

function viewDir() {
  return path.join(path.dirname(path.resolve(shardsRoot())), "view");
}

function clearSymlinks(dir) {
  if (!fs.existsSync(dir)) return;
  for (const name of fs.readdirSync(dir)) {
    const full = path.join(dir, name);
    const stat = fs.lstatSync(full);
    if (stat.isSymbolicLink()) {
      fs.unlinkSync(full);
      continue;
    }
    if (stat.isDirectory()) clearSymlinks(full);
  }
}

function makeView() {
  const root = shardsRoot();
  if (!root) {
    process.stderr.write("set GALION_KNOWLEDGE_SHARDS\n");
    return 2;
  }
  const problem = guard(root);
  if (problem) {
    process.stderr.write(problem + "\n");
    return 2;
  }
  const destRoot = viewDir();
  const destProblem = guard(destRoot);
  if (destProblem) {
    process.stderr.write(destProblem + "\n");
    return 2;
  }
  const live = process.env.GALION_HORBM_KNOWLEDGE;
  if (live && (inside(destRoot, live) || inside(live, destRoot))) {
    process.stderr.write("refusing to build a view on GALION_HORBM_KNOWLEDGE\n");
    return 2;
  }
  fs.mkdirSync(destRoot, { recursive: true });
  clearSymlinks(destRoot);
  const cards = load();
  for (const item of cards) {
    const folder = path.join(destRoot, item.shard);
    fs.mkdirSync(folder, { recursive: true });
    const dest = path.join(folder, path.basename(item.file));
    if (fs.existsSync(dest)) {
      const stat = fs.lstatSync(dest);
      if (!stat.isSymbolicLink()) {
        process.stderr.write(`refusing to replace a real file: ${dest}\n`);
        return 2;
      }
      fs.unlinkSync(dest);
    }
    const rel = path.relative(folder, item.file);
    fs.symlinkSync(rel, dest);
  }
  fs.writeFileSync(
    path.join(destRoot, "SOURCE.txt"),
    "symlinks only, read-only view of GALION_KNOWLEDGE_SHARDS\n",
    "utf8"
  );
  process.stdout.write(`ok view=${destRoot} cards=${cards.length}\n`);
  return 0;
}

function plan() {
  const root = shardsRoot();
  if (!root) {
    process.stderr.write("set GALION_KNOWLEDGE_SHARDS\n");
    return 2;
  }
  const problem = guard(root);
  if (problem) {
    process.stderr.write(problem + "\n");
    return 2;
  }
  const index =
    process.env.GALION_CARDGEN_INDEX ||
    path.join(path.dirname(path.resolve(root)), "horbm-index");
  const indexProblem = guard(index);
  if (indexProblem) {
    process.stderr.write(indexProblem + "\n");
    return 2;
  }
  const live = process.env.GALION_HORBM_KNOWLEDGE;
  if (live && (inside(index, live) || real(index) === real(live))) {
    process.stderr.write("refusing: that index is the live GALION_HORBM_KNOWLEDGE\n");
    return 2;
  }
  const view = viewDir();
  process.stdout.write(
    "cargo run --release --manifest-path v2/memory/Cargo.toml -- --knowledge " +
      index +
      " import " +
      view +
      "\n"
  );
  process.stderr.write(
    "This imports into a new index. horbm-memory archives cards that are not in the import set, so do not point --knowledge at the live pack.\n"
  );
  return 0;
}

function main() {
  try {
    const cmd = process.argv[2] || "check";
    if (cmd === "check") return process.exit(check());
    if (cmd === "list") {
      process.stdout.write(JSON.stringify(load(), null, 2) + "\n");
      return process.exit(0);
    }
    if (cmd === "count") {
      process.stdout.write(String(load().length) + "\n");
      return process.exit(0);
    }
    if (cmd === "view") return process.exit(makeView());
    if (cmd === "plan") return process.exit(plan());
    process.stderr.write("use: check | list | count | view | plan\n");
    return process.exit(2);
  } catch (err) {
    process.stderr.write((err && err.message ? err.message : String(err)) + "\n");
    process.exit(err && err.code === "PROTECTED" ? 2 : 1);
  }
}

module.exports = { load, shardsRoot, guard, isCard };

if (require.main === module) main();
