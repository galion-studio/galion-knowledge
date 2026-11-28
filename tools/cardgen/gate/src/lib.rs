// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Galion Labs

//! Truth gate for generated Knowledge V2 cards.
//!
//! A card is written only when its quoted span is in the stored source,
//! the source is open and attributed, the schema accepts the card, and
//! the NLI model says the span entails the claim. A miss is a reject.
//! The voice still says "I don't know." when no card matches.

mod config;
mod decide;
mod draft;
mod error;
mod nli;
mod text;
mod write;

pub use config::Config;
pub use decide::{finish_work, nli_failure, prepare_work, Decision, ExistingCard, Reason};
pub use draft::{DraftFile, LoadedDraft, SourceBody};
pub use error::{GateError, Result};
pub use nli::{NliPair, NliScore, Scorer};
pub use text::source_text_from_bytes;
pub use write::{load_existing, output_protected, resolve_under, run, RunPaths, Summary};
