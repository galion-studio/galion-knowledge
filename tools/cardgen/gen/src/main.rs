// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Galion Labs

#![forbid(unsafe_code)]

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};

use cardgen::run::{self, GenerateOpts};
use cardgen::serve::Engine;
use cardgen::{galion_root, DEFAULT_PORT};

#[derive(Parser)]
#[command(
    name = "cardgen",
    version,
    about = "Draft Knowledge V2 cards from local passages. Does not listen unless you run serve or generate --spawn."
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Run llama-server on 127.0.0.1 until it exits.
    Serve(EngineArgs),
    /// Turn sources/<shard>.jsonl into draft cards.
    Generate(GenerateArgs),
}

#[derive(Args)]
struct EngineArgs {
    /// GGUF path. Default: $GALION_ROOT/models/qwen2.5-1.5b-instruct-q8_0.gguf
    #[arg(long)]
    model: Option<PathBuf>,
    /// llama-server binary. Default: $GALION_ROOT/models/llama.cpp/llama-server
    #[arg(long)]
    llama_server: Option<PathBuf>,
    #[arg(long, default_value = "127.0.0.1")]
    host: String,
    #[arg(long, default_value_t = DEFAULT_PORT)]
    port: u16,
    /// Parallel llama-server slots. 8 * 4096 equals the published context length.
    #[arg(long, default_value_t = 8)]
    slots: usize,
    /// Context tokens per slot, before the published 32768 cap.
    #[arg(long, default_value_t = 4096)]
    ctx: u32,
    #[arg(long, default_value_t = 2048)]
    batch: u32,
    #[arg(long, default_value_t = 512)]
    ubatch: u32,
}

#[derive(Args)]
struct GenerateArgs {
    #[command(flatten)]
    engine: EngineArgs,
    /// C1 directory of `<shard>.jsonl`, or one jsonl file.
    #[arg(long)]
    sources: Option<PathBuf>,
    /// Draft root. Cards go to `<out>/<shard>/`. Never the knowledge tree.
    #[arg(long)]
    out: Option<PathBuf>,
    /// Start llama-server for this run and stop it on exit.
    #[arg(long)]
    spawn: bool,
    /// One shard stem, for example `000`.
    #[arg(long)]
    shard: Option<String>,
    /// Stop after this many passages.
    #[arg(long)]
    limit: Option<usize>,
    /// Parse the jsonl and print counts. Does not connect and does not write.
    #[arg(long)]
    dry_run: bool,
}

fn main() -> ExitCode {
    match run_main() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("cardgen: {err}");
            ExitCode::from(err.code as u8)
        }
    }
}

fn run_main() -> cardgen::Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Serve(args) => {
            let engine = engine_from(&args)?;
            run::serve(engine)
        }
        Commands::Generate(args) => {
            let root = galion_root();
            run::generate(GenerateOpts {
                sources: args
                    .sources
                    .unwrap_or_else(|| root.join("knowledge-gen/sources")),
                out: args
                    .out
                    .unwrap_or_else(|| root.join("knowledge-gen/shards")),
                host: args.engine.host,
                port: args.engine.port,
                slots: args.engine.slots,
                ctx: args.engine.ctx,
                batch: args.engine.batch,
                ubatch: args.engine.ubatch,
                spawn: args.spawn,
                model: Some(args.engine.model.unwrap_or_else(run::default_model)),
                llama_server: args.engine.llama_server,
                limit: args.limit,
                shard: args.shard,
                dry_run: args.dry_run,
            })
        }
    }
}

fn engine_from(args: &EngineArgs) -> cardgen::Result<Engine> {
    Ok(Engine {
        model: args.model.clone().unwrap_or_else(run::default_model),
        llama_server: run::resolve_server(args.llama_server.clone())?,
        host: args.host.clone(),
        port: args.port,
        slots: args.slots,
        ctx: args.ctx,
        batch: args.batch,
        ubatch: args.ubatch,
    })
}
