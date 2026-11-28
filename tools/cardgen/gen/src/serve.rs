// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Galion Labs

//! Build the llama-server command. cardgen does not bind a socket itself.

use std::fs::{self, File};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};

use crate::{fit_context, require_loopback, Error, Result, PUBLISHED_MAX_POS};

#[derive(Debug, Clone)]
pub struct Engine {
    pub model: std::path::PathBuf,
    pub llama_server: std::path::PathBuf,
    pub host: String,
    pub port: u16,
    pub slots: usize,
    pub ctx: u32,
    pub batch: u32,
    pub ubatch: u32,
}

pub fn prepare(mut engine: Engine) -> Result<Engine> {
    require_loopback(&engine.host, engine.port)?;
    if engine.batch == 0
        || engine.ubatch == 0
        || engine.ubatch > engine.batch
        || engine.batch > 8192
    {
        return Err(Error::refused(
            "batch must be 1..=8192 and ubatch must be between 1 and batch",
        ));
    }
    engine.ctx = fit_context(engine.slots, engine.ctx)?;
    if !engine.model.is_file() {
        return Err(Error::unavailable(format!(
            "model file not found: {}",
            engine.model.display()
        )));
    }
    if !engine.llama_server.is_file() {
        return Err(Error::unavailable(format!(
            "llama-server not found: {}. Run tools/cardgen/gen/fetch-llama.sh",
            engine.llama_server.display()
        )));
    }
    Ok(engine)
}

/// Arguments passed to llama.cpp `llama-server` (MIT).
///
/// `--kv-unified-per-slot` without `-c` sizes the shared KV pool to
/// slots * ctx. Continuous batching (`-cb`) is what keeps the GPU full
/// while several passages are in flight. Q8 KV cache leaves room for those
/// slots next to the Q8 weights. `--host` is always the loopback address
/// the caller already checked.
pub fn server_args(engine: &Engine) -> Vec<String> {
    vec![
        "--host".into(),
        engine.host.clone(),
        "--port".into(),
        engine.port.to_string(),
        "-m".into(),
        engine.model.display().to_string(),
        "--alias".into(),
        "cardgen".into(),
        "-ngl".into(),
        "all".into(),
        "--split-mode".into(),
        "none".into(),
        "-np".into(),
        engine.slots.to_string(),
        "--kv-unified-per-slot".into(),
        engine.ctx.to_string(),
        "-cb".into(),
        "-b".into(),
        engine.batch.to_string(),
        "-ub".into(),
        engine.ubatch.to_string(),
        "-ctk".into(),
        "q8_0".into(),
        "-ctv".into(),
        "q8_0".into(),
        "-fa".into(),
        "on".into(),
        "--jinja".into(),
        "--metrics".into(),
        "--cors-origins".into(),
        "localhost".into(),
    ]
}

pub struct ServerChild {
    child: Option<Child>,
}

impl ServerChild {
    pub fn spawn(binary: &Path, args: &[String], log_path: Option<&Path>) -> Result<Self> {
        let mut command = Command::new(binary);
        command.args(args).stdin(Stdio::null());
        if let Some(path) = log_path {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            let file = File::create(path)?;
            let err = file.try_clone()?;
            command.stdout(Stdio::from(file)).stderr(Stdio::from(err));
        } else {
            command.stdout(Stdio::inherit()).stderr(Stdio::inherit());
        }
        let child = command.spawn().map_err(|err| {
            Error::unavailable(format!("could not start {}: {err}", binary.display()))
        })?;
        Ok(Self { child: Some(child) })
    }

    pub fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    pub fn wait(&mut self) -> Result<ExitStatus> {
        let child = self
            .child
            .as_mut()
            .ok_or_else(|| Error::interrupted("llama-server is not running"))?;
        child.wait().map_err(Error::from)
    }
}

impl Drop for ServerChild {
    fn drop(&mut self) {
        self.stop();
    }
}

pub fn pool_tokens(slots: usize, ctx: u32) -> u32 {
    slots as u32 * ctx
}

pub fn published_pool_note(slots: usize, ctx: u32) -> String {
    format!(
        "plan slots={slots} ctx_per_slot={ctx} pool_tokens={} max_position_embeddings={PUBLISHED_MAX_POS} batch=2048 ubatch=512 cache_k=q8_0 cache_v=q8_0 flash_attn=on cont_batching=on gpu_layers=all split_mode=none",
        pool_tokens(slots, ctx)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn engine() -> Engine {
        Engine {
            model: PathBuf::from("model.gguf"),
            llama_server: PathBuf::from("llama-server"),
            host: "127.0.0.1".into(),
            port: 18080,
            slots: 8,
            ctx: 4096,
            batch: 2048,
            ubatch: 512,
        }
    }

    #[test]
    fn args_bind_only_loopback_and_enable_batching() {
        let args = server_args(&engine());
        assert!(args.windows(2).any(|pair| pair == ["--host", "127.0.0.1"]));
        assert!(args.windows(2).any(|pair| pair == ["--port", "18080"]));
        assert!(args.iter().any(|arg| arg == "-cb"));
        assert!(args.iter().any(|arg| arg == "--metrics"));
        assert!(args.windows(2).any(|pair| pair == ["-np", "8"]));
        assert!(args
            .windows(2)
            .any(|pair| pair == ["--kv-unified-per-slot", "4096"]));
        assert!(!args
            .iter()
            .any(|arg| arg.contains("0.0.0.0") || arg == "7881" || arg == "7882"));
        assert!(!args.iter().any(|arg| arg == "--tools" || arg == "--agent"));
        assert!(!args.iter().any(|arg| arg == "-c" || arg == "--ctx-size"));
    }

    #[test]
    fn eight_slots_fill_the_published_context() {
        assert_eq!(pool_tokens(8, 4096), 32768);
    }
}
