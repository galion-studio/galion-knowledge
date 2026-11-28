// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Galion Labs

//! Fill the llama-server slots with passages and write draft cards.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crate::draft::{decide, draft_schema, miss_line, user_message, Outcome};
use crate::gpu::{self, GpuSample};
use crate::llm::{self, ChatError, Timings};
use crate::passage::{self, local_miss_reason, slug, Passage, ShardFile};
use crate::serve as server;
use crate::{
    format_stat, galion_root, mean, Error, Result, MISS_ANSWER, PUBLISHED_KV_HEADS,
    PUBLISHED_LAYERS, PUBLISHED_MAX_POS, PUBLISHED_Q8_BYTES, PUBLISHED_QUERY_HEADS,
};
use server::{Engine, ServerChild};

pub struct GenerateOpts {
    pub sources: PathBuf,
    pub out: PathBuf,
    pub host: String,
    pub port: u16,
    pub slots: usize,
    pub ctx: u32,
    pub batch: u32,
    pub ubatch: u32,
    pub spawn: bool,
    pub model: Option<PathBuf>,
    pub llama_server: Option<PathBuf>,
    pub limit: Option<usize>,
    pub shard: Option<String>,
    pub dry_run: bool,
}

#[derive(Clone)]
struct Log {
    file: Arc<Mutex<File>>,
}

impl Log {
    fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        Ok(Self {
            file: Arc::new(Mutex::new(file)),
        })
    }

    fn line(&self, text: &str) {
        self.write(text, true);
    }

    fn file_only(&self, text: &str) {
        self.write(text, false);
    }

    fn write(&self, text: &str, echo: bool) {
        if let Ok(mut file) = self.file.lock() {
            let _ = writeln!(file, "{text}");
            let _ = file.flush();
        }
        if echo {
            println!("{text}");
        }
    }
}

struct Job {
    shard: String,
    card_id: String,
    passage: Passage,
}

#[derive(Default)]
struct Acc {
    prompt: Vec<f64>,
    predicted: Vec<f64>,
}

pub fn generate(opts: GenerateOpts) -> Result<()> {
    if opts.limit == Some(0) {
        return Err(Error::refused("limit must be at least 1"));
    }
    crate::require_loopback(&opts.host, opts.port)?;
    crate::assert_output_allowed(&opts.out)?;
    let loaded = passage::load_sources(&opts.sources, opts.shard.as_deref(), opts.limit)?;
    if opts.dry_run {
        return print_dry_run(&loaded);
    }

    let mut engine = None;
    if opts.spawn {
        engine = Some(server::prepare(Engine {
            model: opts
                .model
                .clone()
                .unwrap_or_else(|| galion_root().join("models/qwen2.5-1.5b-instruct-q8_0.gguf")),
            llama_server: resolve_server(opts.llama_server.clone())?,
            host: opts.host.clone(),
            port: opts.port,
            slots: opts.slots,
            ctx: opts.ctx,
            batch: opts.batch,
            ubatch: opts.ubatch,
        })?);
    } else if opts.batch == 0 || opts.ubatch == 0 || opts.ubatch > opts.batch || opts.batch > 8192 {
        return Err(Error::refused(
            "batch must be 1..=8192 and ubatch must be between 1 and batch",
        ));
    }
    let ctx = engine
        .as_ref()
        .map(|engine| engine.ctx)
        .unwrap_or(crate::fit_context(opts.slots, opts.ctx)?);
    let slots = engine
        .as_ref()
        .map(|engine| engine.slots)
        .unwrap_or(opts.slots);

    fs::create_dir_all(&opts.out)?;
    let log = Log::open(&opts.out.join("gen.log"))?;
    log_published(&log, slots, ctx);
    if ctx != opts.ctx {
        log.line(&format!(
            "ctx_per_slot={ctx} requested={} reason=published_max_position_embeddings_{PUBLISHED_MAX_POS}",
            opts.ctx
        ));
    }
    if engine.is_none() {
        log.line(&format!(
            "client_inflight={slots}. The running server's --parallel should match this. This command did not bind a port."
        ));
    }

    let base = format!("http://{}:{}", opts.host, opts.port);
    let mut server = None;
    if let Some(engine) = &engine {
        let args = server::server_args(engine);
        log.line(&format!("spawn {}", args.join(" ")));
        server = Some(ServerChild::spawn(
            &engine.llama_server,
            &args,
            Some(&opts.out.join("llama-server.log")),
        )?);
        if !llm::wait_healthy(opts.port, 180) {
            return Err(Error::unavailable(
                "llama-server /health did not report ok within 180s. See llama-server.log. Nothing else was bound.",
            ));
        }
        log.line(&format!(
            "llama-server reports ok on {}:{}",
            opts.host, opts.port
        ));
    } else if !llm::health_ok(opts.port) {
        return Err(Error::unavailable(format!(
            "cannot reach {base}/health. Start `cardgen serve` or pass --spawn. This command did not bind a port."
        )));
    }

    let mut jobs = Vec::new();
    let mut resumed = 0usize;
    for shard in &loaded {
        let dir = opts.out.join(&shard.shard);
        crate::assert_output_allowed(&dir)?;
        fs::create_dir_all(&dir)?;
        let misses = load_misses(&dir.join("misses.jsonl"))?;
        let mut used = HashMap::<String, usize>::new();
        for passage in &shard.passages {
            let card_id = next_id(&shard.shard, &passage.passage_id, &mut used);
            if dir.join(format!("{card_id}.json")).is_file() || misses.contains(&passage.passage_id)
            {
                resumed += 1;
                continue;
            }
            jobs.push(Job {
                shard: shard.shard.clone(),
                card_id,
                passage: passage.clone(),
            });
        }
    }
    log.line(&format!(
        "queue jobs={} resumed={resumed} slots={slots}",
        jobs.len()
    ));

    let samples = Arc::new(Mutex::new(Vec::<GpuSample>::new()));
    let stop_gpu = Arc::new(AtomicBool::new(false));
    let sampler = {
        let samples = Arc::clone(&samples);
        let stop_gpu = Arc::clone(&stop_gpu);
        let log = log.clone();
        thread::spawn(move || sample_gpu(samples, stop_gpu, log))
    };

    let stop = Arc::new(AtomicBool::new(false));
    let basic = Arc::new(AtomicBool::new(false));
    let cards = Arc::new(AtomicUsize::new(0));
    let misses_n = Arc::new(AtomicUsize::new(0));
    let draft_json_n = Arc::new(AtomicUsize::new(0));
    let server_failures = Arc::new(AtomicUsize::new(0));
    let write_failures = Arc::new(AtomicUsize::new(0));
    let acc = Arc::new(Mutex::new(Acc::default()));
    let miss_lock = Arc::new(Mutex::new(()));
    let out = Arc::new(opts.out.clone());

    thread::scope(|scope| {
        let (tx, rx) = mpsc::channel::<Job>();
        let rx = Arc::new(Mutex::new(rx));
        for _ in 0..slots {
            let rx = Arc::clone(&rx);
            let stop = Arc::clone(&stop);
            let basic = Arc::clone(&basic);
            let cards = Arc::clone(&cards);
            let misses_n = Arc::clone(&misses_n);
            let draft_json_n = Arc::clone(&draft_json_n);
            let server_failures = Arc::clone(&server_failures);
            let write_failures = Arc::clone(&write_failures);
            let acc = Arc::clone(&acc);
            let miss_lock = Arc::clone(&miss_lock);
            let out = Arc::clone(&out);
            let log = log.clone();
            let port = opts.port;
            scope.spawn(move || loop {
                let job = {
                    let guard = rx.lock().unwrap_or_else(|err| err.into_inner());
                    guard.recv()
                };
                let Ok(job) = job else { break };
                if stop.load(Ordering::Relaxed) {
                    continue;
                }
                work_one(
                    port,
                    &job,
                    &out,
                    &log,
                    &stop,
                    &basic,
                    &cards,
                    &misses_n,
                    &draft_json_n,
                    &server_failures,
                    &write_failures,
                    &acc,
                    &miss_lock,
                );
            });
        }
        for job in jobs {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            if tx.send(job).is_err() {
                break;
            }
        }
    });

    stop_gpu.store(true, Ordering::Relaxed);
    let _ = sampler.join();
    if let Some(text) = llm::metrics(opts.port) {
        log.file_only(&format!("metrics_begin\n{text}metrics_end"));
    } else {
        log.line("metrics not measured");
    }
    if let Some(mut server) = server {
        server.stop();
        log.line("server stopped");
    }

    let acc = acc.lock().unwrap_or_else(|err| err.into_inner());
    let gpu = samples.lock().unwrap_or_else(|err| err.into_inner());
    let utils: Vec<f64> = gpu.iter().filter_map(|sample| sample.util_pct).collect();
    let mem: Vec<f64> = gpu
        .iter()
        .filter_map(|sample| sample.mem_used_mib)
        .collect();
    log.line(&format!(
        "summary cards={} misses={} draft_json={} resumed={resumed} server_failures={} write_failures={}",
        cards.load(Ordering::Relaxed),
        misses_n.load(Ordering::Relaxed),
        draft_json_n.load(Ordering::Relaxed),
        server_failures.load(Ordering::Relaxed),
        write_failures.load(Ordering::Relaxed)
    ));
    log.line(&format!(
        "summary predicted_tokens_per_s_mean={} samples={}",
        format_stat(mean(&acc.predicted)),
        acc.predicted.len()
    ));
    log.line(&format!(
        "summary prompt_tokens_per_s_mean={} samples={}",
        format_stat(mean(&acc.prompt)),
        acc.prompt.len()
    ));
    log.line(&format!(
        "summary gpu_util_pct_mean={} samples={}",
        format_stat(mean(&utils)),
        utils.len()
    ));
    log.line(&format!(
        "summary gpu_mem_used_mib_mean={} samples={}",
        format_stat(mean(&mem)),
        mem.len()
    ));

    if server_failures.load(Ordering::Relaxed) > 0 {
        return Err(Error::interrupted(
            "the llama-server request failed. Passages already written are kept. Run the same command to resume. No miss was recorded for the failed request.",
        ));
    }
    if write_failures.load(Ordering::Relaxed) > 0 {
        return Err(Error::interrupted(
            "a card or miss line could not be written. Run the same command to resume.",
        ));
    }
    Ok(())
}

fn print_dry_run(loaded: &[ShardFile]) -> Result<()> {
    let mut call = 0usize;
    let mut miss = 0usize;
    let mut passages = 0usize;
    for shard in loaded {
        for passage in &shard.passages {
            passages += 1;
            if local_miss_reason(passage).is_some() {
                miss += 1;
            } else {
                call += 1;
            }
        }
    }
    println!(
        "dry-run shards={} passages={passages} would_call={call} would_miss={miss}",
        loaded.len()
    );
    Ok(())
}

fn log_published(log: &Log, slots: usize, ctx: u32) {
    let head = crate::published_head_dim();
    log.line(&format!(
        "published model=Qwen/Qwen2.5-1.5B-Instruct weights_file_bytes={PUBLISHED_Q8_BYTES} hidden={} query_heads={PUBLISHED_QUERY_HEADS} layers={PUBLISHED_LAYERS} kv_heads={PUBLISHED_KV_HEADS} head_dim={head} kv_elements_per_token={} max_position_embeddings={PUBLISHED_MAX_POS}",
        crate::PUBLISHED_HIDDEN,
        crate::published_kv_elements_per_token()
    ));
    log.line(&server::published_pool_note(slots, ctx));
    log.line(
        "published lines are model-card and file-size figures, not a GPU measurement. tokens/s and gpu util below are measured, or marked not measured.",
    );
}

fn work_one(
    port: u16,
    job: &Job,
    out: &Path,
    log: &Log,
    stop: &AtomicBool,
    basic: &AtomicBool,
    cards: &AtomicUsize,
    misses_n: &AtomicUsize,
    draft_json_n: &AtomicUsize,
    server_failures: &AtomicUsize,
    write_failures: &AtomicUsize,
    acc: &Mutex<Acc>,
    miss_lock: &Mutex<()>,
) {
    if let Some(reason) = local_miss_reason(&job.passage) {
        if write_miss(out, job, reason, miss_lock).is_err() {
            write_failures.fetch_add(1, Ordering::Relaxed);
            return;
        }
        misses_n.fetch_add(1, Ordering::Relaxed);
        log.line(&format!(
            "miss id={} passage={} reason={reason}",
            job.card_id, job.passage.passage_id
        ));
        return;
    }
    let max_index = job.passage.candidates.len().saturating_sub(1) as i64;
    let schema = draft_schema(max_index);
    let user = user_message(&job.passage);
    let reply = match complete(port, &schema, &user, basic) {
        Ok(reply) => reply,
        Err(err) => {
            log.line(&format!(
                "server_error passage={} {err}",
                job.passage.passage_id
            ));
            server_failures.fetch_add(1, Ordering::Relaxed);
            stop.store(true, Ordering::Relaxed);
            return;
        }
    };
    remember(acc, &reply.timings);
    let mut speed = format_stat(reply.timings.predicted_per_second);
    let mut outcome = decide(&job.shard, &job.card_id, &job.passage, &reply.content);
    if is_draft_json(&outcome) {
        log.line(&format!(
            "draft_json_retry passage={}",
            job.passage.passage_id
        ));
        if let Ok(second) = complete(port, &schema, &user, basic) {
            remember(acc, &second.timings);
            speed = format_stat(second.timings.predicted_per_second);
            outcome = decide(&job.shard, &job.card_id, &job.passage, &second.content);
        }
    }
    match outcome {
        Outcome::Card(card) => {
            let path = out.join(&job.shard).join(format!("{}.json", card.id));
            if write_atomic(&path, &card.json).is_err() {
                write_failures.fetch_add(1, Ordering::Relaxed);
                log.line(&format!("write_error id={}", card.id));
                return;
            }
            cards.fetch_add(1, Ordering::Relaxed);
            log.line(&format!(
                "card id={} passage={} predicted_per_second={speed}",
                card.id, card.passage_id
            ));
        }
        Outcome::Miss { passage_id, reason } => {
            if write_miss(out, job, &reason, miss_lock).is_err() {
                write_failures.fetch_add(1, Ordering::Relaxed);
                return;
            }
            misses_n.fetch_add(1, Ordering::Relaxed);
            if reason == "draft_json" {
                draft_json_n.fetch_add(1, Ordering::Relaxed);
            }
            log.line(&format!(
                "miss id={} passage={passage_id} reason={reason} predicted_per_second={speed}",
                job.card_id
            ));
        }
    }
}

fn is_draft_json(outcome: &Outcome) -> bool {
    matches!(outcome, Outcome::Miss { reason, .. } if reason == "draft_json")
}

fn complete(
    port: u16,
    schema: &serde_json::Value,
    user: &str,
    basic: &AtomicBool,
) -> std::result::Result<llm::ChatReply, ChatError> {
    let full = !basic.load(Ordering::Relaxed);
    match llm::chat(port, schema, user, full) {
        Err(err) if err.bad_request() && full => {
            basic.store(true, Ordering::Relaxed);
            llm::chat(port, schema, user, false)
        }
        Err(err) if err.server_down() => {
            thread::sleep(Duration::from_millis(300));
            let full = !basic.load(Ordering::Relaxed);
            llm::chat(port, schema, user, full)
        }
        other => other,
    }
}

fn remember(acc: &Mutex<Acc>, timings: &Timings) {
    let mut acc = acc.lock().unwrap_or_else(|err| err.into_inner());
    if let Some(value) = timings.prompt_per_second {
        acc.prompt.push(value);
    }
    if let Some(value) = timings.predicted_per_second {
        acc.predicted.push(value);
    }
}

fn write_miss(out: &Path, job: &Job, reason: &str, lock: &Mutex<()>) -> Result<()> {
    let path = out.join(&job.shard).join("misses.jsonl");
    let line = miss_line(&job.shard, &job.passage.passage_id, reason);
    if !line.contains(MISS_ANSWER) {
        return Err(Error::interrupted("miss line lost the required answer"));
    }
    let _guard = lock.lock().unwrap_or_else(|err| err.into_inner());
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    file.write_all(line.as_bytes())?;
    Ok(())
}

fn write_atomic(path: &Path, body: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, body)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

fn load_misses(path: &Path) -> Result<HashSet<String>> {
    if !path.exists() {
        return Ok(HashSet::new());
    }
    let text = fs::read_to_string(path)?;
    let mut ids = HashSet::new();
    for (number, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let value: serde_json::Value = serde_json::from_str(line)
            .map_err(|err| Error::refused(format!("{}:{}: {err}", path.display(), number + 1)))?;
        if value["answer"].as_str() != Some(MISS_ANSWER) {
            return Err(Error::refused(format!(
                "{}:{}: answer is not {MISS_ANSWER}",
                path.display(),
                number + 1
            )));
        }
        let id = value["passage_id"].as_str().ok_or_else(|| {
            Error::refused(format!(
                "{}:{}: missing passage_id",
                path.display(),
                number + 1
            ))
        })?;
        ids.insert(id.to_string());
    }
    Ok(ids)
}

fn next_id(shard: &str, passage_id: &str, used: &mut HashMap<String, usize>) -> String {
    let base = format!("gen.{shard}.{}", slug(passage_id));
    let count = used.entry(base.clone()).or_insert(0);
    *count += 1;
    if *count == 1 {
        base
    } else {
        format!("{base}-{}", *count)
    }
}

fn sample_gpu(samples: Arc<Mutex<Vec<GpuSample>>>, stop: Arc<AtomicBool>, log: Log) {
    match gpu::sample_once() {
        Some(rows) => record_gpu(&samples, &log, &rows),
        None => {
            log.line("gpu not measured");
            return;
        }
    }
    while !stop.load(Ordering::Relaxed) {
        thread::sleep(Duration::from_secs(2));
        if stop.load(Ordering::Relaxed) {
            break;
        }
        if let Some(rows) = gpu::sample_once() {
            record_gpu(&samples, &log, &rows);
        }
    }
}

fn record_gpu(samples: &Mutex<Vec<GpuSample>>, log: &Log, rows: &[GpuSample]) {
    let mut guard = samples.lock().unwrap_or_else(|err| err.into_inner());
    for (index, sample) in rows.iter().enumerate() {
        log.file_only(&gpu::format_sample(index, sample));
        guard.push(sample.clone());
    }
}

pub fn serve(engine: Engine) -> Result<()> {
    let engine = server::prepare(engine)?;
    let args = server::server_args(&engine);
    println!("{}", server::published_pool_note(engine.slots, engine.ctx));
    println!(
        "published lines are model-card figures, not a GPU measurement. llama-server will log its own timings."
    );
    println!("spawn {}", args.join(" "));
    let mut child = ServerChild::spawn(&engine.llama_server, &args, None)?;
    if !llm::wait_healthy(engine.port, 180) {
        return Err(Error::unavailable(
            "llama-server /health did not report ok within 180s. Nothing else was bound.",
        ));
    }
    println!("llama-server reports ok on {}:{}", engine.host, engine.port);
    let status = child.wait()?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::interrupted(format!("llama-server exited {status}")))
    }
}

pub fn resolve_server(flag: Option<PathBuf>) -> Result<PathBuf> {
    if let Some(path) = flag {
        if path.is_file() {
            return Ok(path);
        }
        return Err(Error::unavailable(format!(
            "llama-server not found: {}",
            path.display()
        )));
    }
    if let Some(value) = std::env::var_os("GALION_LLAMA_SERVER") {
        let path = PathBuf::from(value);
        if path.is_file() {
            return Ok(path);
        }
    }
    let default = galion_root().join("models/llama.cpp/llama-server");
    if default.is_file() {
        return Ok(default);
    }
    Err(Error::unavailable(
        "llama-server not found. Run tools/cardgen/gen/fetch-llama.sh or pass --llama-server. Nothing was bound.",
    ))
}

pub fn default_model() -> PathBuf {
    galion_root().join("models/qwen2.5-1.5b-instruct-q8_0.gguf")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_ids_stay_in_the_schema_pattern() {
        let mut used = HashMap::new();
        let first = next_id("000", "Hello World", &mut used);
        let second = next_id("000", "Hello World", &mut used);
        assert_eq!(first, "gen.000.hello-world");
        assert_eq!(second, "gen.000.hello-world-2");
        assert!(passage::slug_ok(&first));
        assert!(passage::slug_ok(&second));
    }
}
