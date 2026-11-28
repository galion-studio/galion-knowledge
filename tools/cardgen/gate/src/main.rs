// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Galion Labs

use std::path::PathBuf;
use std::process::ExitCode;

use cardgate::{run, Config, RunPaths};
use clap::Parser;

#[derive(Parser)]
#[command(
    name = "cardgate",
    about = "Check generated Knowledge V2 cards against stored sources and an NLI model."
)]
struct Cli {
    /// Directory of draft JSON files, or one JSONL file.
    #[arg(long)]
    drafts: PathBuf,
    /// Root of the stored source files the drafts name.
    #[arg(long)]
    sources: PathBuf,
    /// Knowledge V2 schema.json.
    #[arg(long)]
    schema: PathBuf,
    /// Where to write shards/, rejects/, and gate-report.jsonl.
    #[arg(long)]
    out: PathBuf,
    /// Existing card tree to dedupe against. Repeat for more than one tree.
    #[arg(long)]
    existing: Vec<PathBuf>,
    /// Extra directory the gate must not write inside.
    #[arg(long)]
    protect: Vec<PathBuf>,
    /// Override the embedded gate.toml.
    #[arg(long)]
    config: Option<PathBuf>,
    /// Directory with model.onnx, tokenizer.json, and config.json.
    #[arg(long)]
    model: Option<PathBuf>,
    /// Path to libonnxruntime.so. Defaults to ORT_DYLIB_PATH or <model>/ort/.
    #[arg(long)]
    ort: Option<PathBuf>,
    /// Score this many claim/span pairs per GPU batch.
    #[arg(long, default_value_t = 64)]
    batch_size: usize,
    /// Cards per shard directory.
    #[arg(long, default_value_t = 100)]
    shard_size: usize,
    /// Score on CPU. This is not the GPU pass.
    #[arg(long)]
    cpu: bool,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let config = match &cli.config {
        Some(path) => Config::from_path(path),
        None => Config::embedded(),
    };
    let config = match config {
        Ok(config) => config,
        Err(err) => {
            eprintln!("cardgate: {err}");
            return ExitCode::from(1);
        }
    };
    let summary = run(&RunPaths {
        drafts: cli.drafts,
        sources: cli.sources,
        schema: cli.schema,
        out: cli.out,
        existing: cli.existing,
        protect: cli.protect,
        config,
        shard_size: cli.shard_size,
        batch_size: cli.batch_size,
        model_dir: cli.model,
        ort_dylib: cli.ort,
        cpu: cli.cpu,
    });
    match summary {
        Ok(summary) => {
            eprintln!(
                "cardgate: drafts {} passed {} rejected {} shards {}",
                summary.drafts, summary.passed, summary.rejected, summary.shards
            );
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("cardgate: {err}");
            ExitCode::from(1)
        }
    }
}
