// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Galion Labs

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

use cardgen_sources::cards::load_cards;
use cardgen_sources::harvest::{harvest, HarvestOptions};
use cardgen_sources::plan::{check_plan, default_cards, write_plan};

#[derive(Parser)]
#[command(
    name = "cardgen-sources",
    about = "Build the 4200-topic plan and harvest open-licence passages for Knowledge V2."
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Expand data/shards.json into plan/NNN.jsonl and check it.
    Plan {
        /// Rewrite plan/NNN.jsonl from the assignment.
        #[arg(long)]
        write: bool,
        /// Existing Knowledge V2 cards. Titles that match are rejected.
        #[arg(long)]
        cards: Option<PathBuf>,
    },
    /// Fetch 1–3 passages per topic into {root}/sources/NNN.jsonl.
    Harvest {
        /// Output root. sources/ and cache/ are created under it.
        #[arg(long, default_value = "/mnt/g/galion/knowledge-gen")]
        root: PathBuf,
        /// Existing cards, used to flag URLs that are already cited.
        #[arg(long)]
        cards: Option<PathBuf>,
        /// One shard id, 001 through 042. Default: every shard.
        #[arg(long)]
        shard: Option<String>,
        /// Stop after this many pending topics in each selected shard.
        #[arg(long)]
        limit: Option<usize>,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Command::Plan { write, cards } => {
            let cards = cards.unwrap_or_else(default_cards);
            let index = match load_cards(&cards) {
                Ok(index) => index,
                Err(err) => {
                    eprintln!("cardgen-sources: {err}");
                    return ExitCode::from(2);
                }
            };
            if write {
                match write_plan(&index) {
                    Ok(count) => println!("wrote {count} topics into plan/"),
                    Err(err) => {
                        eprintln!("cardgen-sources: {err}");
                        return ExitCode::from(3);
                    }
                }
            }
            match check_plan(&index) {
                Ok(count) => {
                    println!("plan ok: {count} topics, 42 shards");
                    ExitCode::from(0)
                }
                Err(err) => {
                    eprintln!("cardgen-sources: {err}");
                    ExitCode::from(3)
                }
            }
        }
        Command::Harvest {
            root,
            cards,
            shard,
            limit,
        } => {
            let cards = cards.unwrap_or_else(default_cards);
            let index = match load_cards(&cards) {
                Ok(index) => index,
                Err(err) => {
                    eprintln!("cardgen-sources: {err}");
                    return ExitCode::from(2);
                }
            };
            match harvest(
                &HarvestOptions { root, shard, limit },
                &index,
            ) {
                Ok(summary) => {
                    println!(
                        "ok={} miss={} error={} already_done={}",
                        summary.ok, summary.miss, summary.error, summary.skipped
                    );
                    if summary.error > 0 {
                        ExitCode::from(1)
                    } else {
                        ExitCode::from(0)
                    }
                }
                Err((code, err)) => {
                    eprintln!("cardgen-sources: {err}");
                    ExitCode::from(code)
                }
            }
        }
    }
}
