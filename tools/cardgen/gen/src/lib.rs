// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Galion Labs

//! Draft Knowledge V2 cards from source passages.
//!
//! The model may only choose sentence indexes. The quote text is copied from
//! the passage. A claim that does not survive that check becomes the miss
//! sentence `I don't know.`

#![forbid(unsafe_code)]

use std::path::Path;

pub mod draft;
pub mod gpu;
pub mod llm;
pub mod passage;
pub mod run;
pub mod serve;

/// Exact miss sentence. Callers compare it byte for byte.
pub const MISS_ANSWER: &str = "I don't know.";

/// Published Qwen2.5-1.5B-Instruct config.
/// Source: https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct/raw/main/config.json
/// Read 2026-11-28. These are model-card figures, not a GPU measurement.
pub const PUBLISHED_HIDDEN: u32 = 1536;
pub const PUBLISHED_QUERY_HEADS: u32 = 12;
pub const PUBLISHED_LAYERS: u32 = 28;
pub const PUBLISHED_KV_HEADS: u32 = 2;
pub const PUBLISHED_MAX_POS: u32 = 32768;

/// Published size of `qwen2.5-1.5b-instruct-q8_0.gguf` from the Hugging Face
/// tree API for `Qwen/Qwen2.5-1.5B-Instruct-GGUF`, read 2026-11-28.
pub const PUBLISHED_Q8_BYTES: u64 = 1_894_532_128;

pub const DEFAULT_PORT: u16 = 18080;
pub const VOICE_LIVE_PORT: u16 = 7881;
pub const VOICE_TEST_PORT: u16 = 7882;

pub fn published_head_dim() -> u32 {
    PUBLISHED_HIDDEN / PUBLISHED_QUERY_HEADS
}

pub fn published_kv_elements_per_token() -> u32 {
    2 * PUBLISHED_LAYERS * PUBLISHED_KV_HEADS * published_head_dim()
}

#[derive(Debug)]
pub struct Error {
    pub code: i32,
    pub message: String,
}

impl Error {
    pub fn refused(message: impl Into<String>) -> Self {
        Self {
            code: 1,
            message: message.into(),
        }
    }

    pub fn unavailable(message: impl Into<String>) -> Self {
        Self {
            code: 2,
            message: message.into(),
        }
    }

    pub fn interrupted(message: impl Into<String>) -> Self {
        Self {
            code: 3,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl From<std::io::Error> for Error {
    fn from(err: std::io::Error) -> Self {
        Self::interrupted(err.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn galion_root() -> std::path::PathBuf {
    match std::env::var_os("GALION_ROOT") {
        Some(value) if !value.is_empty() => std::path::PathBuf::from(value),
        _ => std::path::PathBuf::from("/mnt/g/galion"),
    }
}

/// The process may open a client socket, and `serve` may spawn llama-server.
/// Both are allowed only for 127.0.0.1, and never for the voice ports.
pub fn require_loopback(host: &str, port: u16) -> Result<()> {
    if host != "127.0.0.1" {
        return Err(Error::refused(format!(
            "host must be 127.0.0.1, got {host}"
        )));
    }
    if port == 0 || port == VOICE_LIVE_PORT || port == VOICE_TEST_PORT {
        return Err(Error::refused(format!(
            "port {port} is refused. The live voice service is {VOICE_LIVE_PORT} and the voice test service is {VOICE_TEST_PORT}. cardgen defaults to {DEFAULT_PORT}."
        )));
    }
    Ok(())
}

/// Generated cards stay outside the published knowledge tree.
pub fn assert_output_allowed(path: &Path) -> Result<()> {
    let lowered = path_key(path);
    for banned in ["v2/data/cards", "v2/shards", "galion_horbm_knowledge"] {
        if lowered.contains(banned) {
            return Err(Error::refused(format!(
                "refusing to write cards under {banned}: {}",
                path.display()
            )));
        }
    }
    if let Some(root) = std::env::var_os("GALION_HORBM_KNOWLEDGE") {
        let root = std::path::PathBuf::from(root);
        if path.starts_with(&root) {
            return Err(Error::refused(format!(
                "refusing to write inside GALION_HORBM_KNOWLEDGE ({})",
                root.display()
            )));
        }
    }
    Ok(())
}

fn path_key(path: &Path) -> String {
    path.to_string_lossy()
        .replace('\\', "/")
        .to_ascii_lowercase()
}

/// Fit the slot pool inside the published context length.
/// Returns the ctx per slot that will actually be requested.
pub fn fit_context(slots: usize, ctx: u32) -> Result<u32> {
    if !(1..=32).contains(&slots) {
        return Err(Error::refused("slots must be 1..=32"));
    }
    if !(1024..=PUBLISHED_MAX_POS).contains(&ctx) {
        return Err(Error::refused(
            "ctx must be 1024..=32768 (published max_position_embeddings)",
        ));
    }
    let slots_u = slots as u32;
    if slots_u.saturating_mul(ctx) <= PUBLISHED_MAX_POS {
        return Ok(ctx);
    }
    let fitted = PUBLISHED_MAX_POS / slots_u;
    if fitted < 1024 {
        return Err(Error::refused(
            "slots leave fewer than 1024 tokens inside published max_position_embeddings 32768",
        ));
    }
    Ok(fitted)
}

pub fn mean(values: &[f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let sum: f64 = values.iter().sum();
    Some(sum / values.len() as f64)
}

pub fn format_stat(value: Option<f64>) -> String {
    match value {
        Some(number) => format!("{number:.3}"),
        None => "not measured".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn published_architecture_arithmetic() {
        assert_eq!(published_head_dim(), 128);
        assert_eq!(published_kv_elements_per_token(), 14336);
        assert_eq!(PUBLISHED_Q8_BYTES, 1_894_532_128);
        assert_eq!(8 * 4096, PUBLISHED_MAX_POS);
    }

    #[test]
    fn loopback_refuses_voice_ports_and_other_hosts() {
        assert!(require_loopback("127.0.0.1", 18080).is_ok());
        assert_eq!(require_loopback("0.0.0.0", 18080).unwrap_err().code, 1);
        assert_eq!(require_loopback("127.0.0.1", 7881).unwrap_err().code, 1);
        assert_eq!(require_loopback("127.0.0.1", 7882).unwrap_err().code, 1);
        assert_eq!(require_loopback("127.0.0.1", 0).unwrap_err().code, 1);
    }

    #[test]
    fn output_guard_blocks_the_knowledge_tree() {
        assert!(assert_output_allowed(Path::new("/mnt/g/galion/knowledge-gen/shards")).is_ok());
        assert!(assert_output_allowed(Path::new("/repo/v2/data/cards/world")).is_err());
        assert!(assert_output_allowed(Path::new("/repo/v2/shards/000")).is_err());
        assert!(assert_output_allowed(Path::new("/tmp/GALION_HORBM_KNOWLEDGE/x")).is_err());
    }

    #[test]
    fn context_fit_stays_inside_published_max() {
        assert_eq!(fit_context(8, 4096).unwrap(), 4096);
        assert_eq!(fit_context(16, 4096).unwrap(), 2048);
        assert_eq!(fit_context(32, 4096).unwrap(), 1024);
        assert!(fit_context(0, 4096).is_err());
        assert!(fit_context(40, 4096).is_err());
    }

    #[test]
    fn empty_mean_is_not_measured() {
        assert!(mean(&[]).is_none());
        assert_eq!(format_stat(None), "not measured");
        assert_eq!(mean(&[1.0, 3.0]), Some(2.0));
    }
}
