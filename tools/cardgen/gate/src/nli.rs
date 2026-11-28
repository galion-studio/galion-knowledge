// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Galion Labs

//! NLI: the premise is the quoted span, the hypothesis is the claim.
//!
//! The scorer reads `id2label` from the model `config.json`. A 3-way model
//! (contradiction, entailment, neutral) and a 2-way model (entailment,
//! not-entailment) both work. A model with no entailment label does not load.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::error::{GateError, Result};

#[derive(Debug, Clone, Serialize)]
pub struct NliPair {
    pub premise: String,
    pub hypothesis: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct NliScore {
    pub label: String,
    pub entailment: f32,
    pub contradiction: Option<f32>,
    pub neutral: Option<f32>,
    pub not_entailment: Option<f32>,
    pub truncated: bool,
}

pub trait Scorer {
    fn score_pairs(&mut self, pairs: &[NliPair]) -> Result<Vec<NliScore>>;
}

pub struct OrtScorer {
    _env: ort::environment::Environment,
    session: ort::session::Session,
    tokenizer: tokenizers::Tokenizer,
    labels: Vec<String>,
    entailment: usize,
    contradiction: Option<usize>,
    neutral: Option<usize>,
    not_entailment: Option<usize>,
    input_names: Vec<String>,
    output_name: String,
    max_len: usize,
    batch_size: usize,
}

pub struct OrtPaths<'a> {
    pub model_dir: &'a Path,
    pub dylib: &'a Path,
    pub cpu: bool,
    pub batch_size: usize,
}

impl OrtScorer {
    pub fn open(paths: OrtPaths<'_>) -> Result<Self> {
        if paths.batch_size == 0 {
            return Err(GateError::message("batch size must be at least 1"));
        }
        if !paths.dylib.is_file() {
            return Err(GateError::message(format!(
                "ONNX Runtime library not found at {}",
                paths.dylib.display()
            )));
        }
        let onnx = find_onnx(paths.model_dir)?;
        let tokenizer_path = paths.model_dir.join("tokenizer.json");
        let config_path = paths.model_dir.join("config.json");
        if !tokenizer_path.is_file() || !config_path.is_file() {
            return Err(GateError::message(
                "model directory needs tokenizer.json and config.json next to the onnx file's parent",
            ));
        }
        let (labels, pad_id, max_len) = load_labels(&config_path)?;
        let entailment = label_index(&labels, "entailment").ok_or_else(|| {
            GateError::message("config.json id2label has no entailment label")
        })?;
        let contradiction = label_index(&labels, "contradiction");
        let neutral = label_index(&labels, "neutral");
        let not_entailment = label_index(&labels, "not-entailment");
        let mut tokenizer = tokenizers::Tokenizer::from_file(&tokenizer_path).map_err(|err| {
            GateError::message(format!("tokenizer.json did not load ({err})"))
        })?;
        tokenizer
            .with_truncation(Some(tokenizers::TruncationParams {
                direction: tokenizers::TruncationDirection::Right,
                max_length: max_len,
                strategy: tokenizers::TruncationStrategy::LongestFirst,
                stride: 0,
            }))
            .map_err(|err| GateError::message(format!("tokenizer truncation was refused ({err})")))?;
        tokenizer.with_padding(Some(tokenizers::PaddingParams {
            strategy: tokenizers::PaddingStrategy::BatchLongest,
            direction: tokenizers::PaddingDirection::Right,
            pad_to_multiple_of: None,
            pad_id,
            pad_type_id: 0,
            pad_token: "[PAD]".to_string(),
        }));

        let env = ort::init_from(paths.dylib)
            .map_err(|err| GateError::message(format!("ONNX Runtime did not load ({err})")))?
            .build()
            .map_err(|err| GateError::message(format!("ONNX Runtime did not start ({err})")))?;
        let mut builder = ort::session::Session::builder(&env)
            .map_err(|err| GateError::message(err.to_string()))?
            .with_optimization_level(ort::session::builder::GraphOptimizationLevel::Level3)
            .map_err(|err| GateError::message(err.to_string()))?
            .with_intra_threads(1)
            .map_err(|err| GateError::message(err.to_string()))?;
        if !paths.cpu {
            builder = builder
                .with_execution_providers([ort::ep::CUDA::default().build().error_on_failure()])
                .map_err(|err| {
                    GateError::message(format!(
                        "CUDA execution provider did not register ({err}). Refusing to score on CPU. Pass --cpu only on a machine with no GPU."
                    ))
                })?;
        }
        let session = builder
            .commit_from_file(&onnx)
            .map_err(|err| GateError::message(format!("the onnx model did not load ({err})")))?;
        let input_names = session
            .inputs()
            .iter()
            .map(|input| input.name().to_string())
            .collect::<Vec<_>>();
        for name in &input_names {
            if !matches!(name.as_str(), "input_ids" | "attention_mask" | "token_type_ids") {
                return Err(GateError::message(format!(
                    "model input `{name}` is not supplied"
                )));
            }
        }
        if !input_names.iter().any(|name| name == "input_ids") {
            return Err(GateError::message("model has no input_ids input"));
        }
        let output_name = if session.outputs().iter().any(|output| output.name() == "logits") {
            "logits".to_string()
        } else {
            session
                .outputs()
                .first()
                .map(|output| output.name().to_string())
                .ok_or_else(|| GateError::message("model has no outputs"))?
        };
        Ok(Self {
            _env: env,
            session,
            tokenizer,
            labels,
            entailment,
            contradiction,
            neutral,
            not_entailment,
            input_names,
            output_name,
            max_len,
            batch_size: paths.batch_size,
        })
    }
}

impl Scorer for OrtScorer {
    fn score_pairs(&mut self, pairs: &[NliPair]) -> Result<Vec<NliScore>> {
        let mut scores = Vec::with_capacity(pairs.len());
        for chunk in pairs.chunks(self.batch_size) {
            scores.extend(self.score_chunk(chunk)?);
        }
        Ok(scores)
    }
}

impl OrtScorer {
    fn score_chunk(&mut self, pairs: &[NliPair]) -> Result<Vec<NliScore>> {
        if pairs.is_empty() {
            return Ok(Vec::new());
        }
        let inputs: Vec<(&str, &str)> = pairs
            .iter()
            .map(|pair| (pair.premise.as_str(), pair.hypothesis.as_str()))
            .collect();
        let encodings = self
            .tokenizer
            .encode_batch(inputs, true)
            .map_err(|err| GateError::message(format!("tokenization failed ({err})")))?;
        let seq = encodings.first().map(|encoding| encoding.len()).unwrap_or(0);
        if seq == 0 || encodings.iter().any(|encoding| encoding.len() != seq) {
            return Err(GateError::message(
                "tokenizer padding did not produce a rectangular batch",
            ));
        }
        let mut ids = Vec::<i64>::with_capacity(pairs.len() * seq);
        let mut mask = Vec::<i64>::with_capacity(pairs.len() * seq);
        let mut types = Vec::<i64>::with_capacity(pairs.len() * seq);
        let mut truncated = Vec::with_capacity(pairs.len());
        for encoding in &encodings {
            truncated.push(encoding.len() >= self.max_len);
            for id in encoding.get_ids() {
                ids.push(i64::from(*id));
            }
            for bit in encoding.get_attention_mask() {
                mask.push(i64::from(*bit));
            }
            for bit in encoding.get_type_ids() {
                types.push(i64::from(*bit));
            }
        }
        let shape = vec![pairs.len() as i64, seq as i64];
        let mut ids_tensor = Some(
            ort::value::Tensor::from_array((shape.clone(), ids))
                .map_err(|err| GateError::message(err.to_string()))?,
        );
        let mut mask_tensor = Some(
            ort::value::Tensor::from_array((shape.clone(), mask))
                .map_err(|err| GateError::message(err.to_string()))?,
        );
        let mut types_tensor = Some(
            ort::value::Tensor::from_array((shape, types))
                .map_err(|err| GateError::message(err.to_string()))?,
        );
        let mut feed: Vec<(std::borrow::Cow<'_, str>, ort::session::SessionInputValue<'_>)> =
            Vec::new();
        for name in &self.input_names {
            let value = match name.as_str() {
                "input_ids" => ids_tensor
                    .take()
                    .ok_or_else(|| GateError::message("input_ids was requested twice"))?
                    .into(),
                "attention_mask" => mask_tensor
                    .take()
                    .ok_or_else(|| GateError::message("attention_mask was requested twice"))?
                    .into(),
                "token_type_ids" => types_tensor
                    .take()
                    .ok_or_else(|| GateError::message("token_type_ids was requested twice"))?
                    .into(),
                other => {
                    return Err(GateError::message(format!(
                        "model input `{other}` is not supplied"
                    )));
                }
            };
            feed.push((std::borrow::Cow::Owned(name.clone()), value));
        }
        let outputs = self
            .session
            .run(feed)
            .map_err(|err| GateError::message(format!("NLI session run failed ({err})")))?;
        let value = &outputs[self.output_name.as_str()];
        let (shape, data) = value.try_extract_tensor::<f32>().map_err(|err| {
            GateError::message(format!(
                "logits were not an f32 tensor on CPU ({err}). Export the model in float32."
            ))
        })?;
        let dims: Vec<usize> = shape.iter().map(|dim| *dim as usize).collect();
        let (rows, cols) = match dims.as_slice() {
            [rows, cols] => (*rows, *cols),
            [cols] if pairs.len() == 1 => (1, *cols),
            _ => {
                return Err(GateError::message(format!(
                    "logits rank was not batch by labels (rank {})",
                    dims.len()
                )));
            }
        };
        if rows != pairs.len() || cols != self.labels.len() || data.len() != rows * cols {
            return Err(GateError::message(
                "logits shape does not match the batch and id2label",
            ));
        }
        let mut scores = Vec::with_capacity(rows);
        for row in 0..rows {
            let logits = &data[row * cols..(row + 1) * cols];
            if logits.iter().any(|logit| !logit.is_finite()) {
                return Err(GateError::message("NLI logits were not finite"));
            }
            let probs = softmax(logits);
            let label = match unique_argmax(&probs) {
                Some(index) => self.labels[index].clone(),
                None => "tie".to_string(),
            };
            scores.push(NliScore {
                label,
                entailment: probs[self.entailment],
                contradiction: self.contradiction.map(|index| probs[index]),
                neutral: self.neutral.map(|index| probs[index]),
                not_entailment: self.not_entailment.map(|index| probs[index]),
                truncated: truncated[row],
            });
        }
        Ok(scores)
    }
}

fn find_onnx(dir: &Path) -> Result<PathBuf> {
    let candidates = [dir.join("model.onnx"), dir.join("onnx").join("model.onnx")];
    candidates
        .into_iter()
        .find(|path| path.is_file())
        .ok_or_else(|| GateError::message(format!("no model.onnx under {}", dir.display())))
}

fn load_labels(path: &Path) -> Result<(Vec<String>, u32, usize)> {
    let text = std::fs::read_to_string(path)?;
    let value: serde_json::Value =
        serde_json::from_str(&text).map_err(|err| GateError::message(err.to_string()))?;
    let map = value
        .get("id2label")
        .and_then(|item| item.as_object())
        .ok_or_else(|| GateError::message("config.json has no id2label object"))?;
    let mut pairs = Vec::new();
    for (key, label) in map {
        let index: usize = key
            .parse()
            .map_err(|_| GateError::message(format!("id2label key `{key}` is not an index")))?;
        let label = label
            .as_str()
            .ok_or_else(|| GateError::message("id2label values must be strings"))?
            .to_string();
        pairs.push((index, label));
    }
    pairs.sort_by_key(|(index, _)| *index);
    if pairs.is_empty() || pairs.iter().enumerate().any(|(i, (index, _))| i != *index) {
        return Err(GateError::message("id2label indices must be 0..n-1"));
    }
    let labels = pairs.into_iter().map(|(_, label)| label).collect();
    let pad_id = value
        .get("pad_token_id")
        .and_then(|item| item.as_u64())
        .unwrap_or(0) as u32;
    let max_len = value
        .get("max_position_embeddings")
        .and_then(|item| item.as_u64())
        .unwrap_or(512)
        .clamp(8, 512) as usize;
    Ok((labels, pad_id, max_len))
}

fn canon(label: &str) -> String {
    label
        .trim()
        .to_ascii_lowercase()
        .replace([' ', '_'], "-")
}

fn label_index(labels: &[String], want: &str) -> Option<usize> {
    labels.iter().position(|label| canon(label) == want)
}

fn softmax(logits: &[f32]) -> Vec<f32> {
    let max = logits.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let exps: Vec<f32> = logits.iter().map(|value| (value - max).exp()).collect();
    let sum: f32 = exps.iter().sum();
    if sum == 0.0 {
        return vec![0.0; logits.len()];
    }
    exps.into_iter().map(|value| value / sum).collect()
}

fn unique_argmax(values: &[f32]) -> Option<usize> {
    let mut best_index = 0;
    let mut best = f32::NEG_INFINITY;
    let mut tied = false;
    for (index, value) in values.iter().enumerate() {
        if *value > best {
            best = *value;
            best_index = index;
            tied = false;
        } else if *value == best {
            tied = true;
        }
    }
    if tied {
        None
    } else {
        Some(best_index)
    }
}
