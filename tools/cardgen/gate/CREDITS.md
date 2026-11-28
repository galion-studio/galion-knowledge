# Credits

Galion cardgate is MIT. Copyright (c) 2026 Galion Labs. See `LICENSE`.

The gate does not ship model weights, ONNX Runtime binaries, or source texts. `fetch-nli.sh` downloads those onto the laptop.

| Piece | What it is | Code licence | Weights licence | Permissive or restrictive |
| --- | --- | --- | --- | --- |
| This crate | The checker | MIT | none | Permissive |
| [ort 2.0.0-rc.15](https://github.com/pykeio/ort) | Rust bindings for ONNX Runtime | MIT OR Apache-2.0 | none | Permissive |
| [ONNX Runtime 1.31](https://github.com/microsoft/onnxruntime) | Inference runtime, `onnxruntime-gpu==1.31.0` on PyPI | MIT | none | Permissive |
| [tokenizers 0.21](https://github.com/huggingface/tokenizers) | Loads `tokenizer.json` | Apache-2.0 | none | Permissive |
| [cross-encoder/nli-deberta-v3-xsmall](https://huggingface.co/cross-encoder/nli-deberta-v3-xsmall) | Default NLI checkpoint. 3 labels: contradiction, entailment, neutral. Model card checked 28 Nov 2026. | Training code is Sentence Transformers, Apache-2.0 | Apache-2.0, as the model card `license` field states | Permissive |
| [microsoft/deberta-v3-xsmall](https://huggingface.co/microsoft/deberta-v3-xsmall) | Base checkpoint inside that NLI model. Model card `license: mit`, checked 28 Nov 2026. | [microsoft/DeBERTa](https://github.com/microsoft/DeBERTa) is MIT | MIT | Permissive |
| [transformers](https://github.com/huggingface/transformers) | Export only. Not linked into the binary. | Apache-2.0 | none | Permissive |
| [optimum](https://github.com/huggingface/optimum) | ONNX export only. Not linked into the binary. | Apache-2.0 | none | Permissive |
| [PyTorch](https://github.com/pytorch/pytorch) | Export only. Not linked into the binary. | BSD-3-Clause | none | Permissive |
| [ONNX](https://github.com/onnx/onnx) | Export only. | Apache-2.0 | none | Permissive |
| clap, serde, serde_json, toml, sha2, regex | Direct Rust dependencies | MIT OR Apache-2.0, except clap which is MIT | none | Permissive |
| [jsonschema](https://github.com/strawlab/jsonschema) 0.61 | Validates the card against `v2/data/schema.json` | MIT | none | Permissive |

## Training corpora named on the NLI model card

These are not downloaded by the gate and are not weights.

- SNLI (`stanfordnlp/snli`): CC BY-SA 4.0. Share-alike. Not non-commercial. More restrictive than MIT or Apache-2.0. Dataset card checked 28 Nov 2026.
- MultiNLI (`nyu-mll/multi_nli`): named on the model card. Its dataset licence was not re-read for this change.

The published NLI checkpoint's own card says Apache-2.0. That is the weights licence the gate relies on.

## A MIT-weights alternative

`MoritzLaurer/DeBERTa-v3-xsmall-mnli-fever-anli-ling-binary` is MIT on its model card (the card sets `license: mit`). It scores entailment against not-entailment, so a contradiction and a neutral look the same. The loader accepts that label set. Point `GALION_NLI_MODEL` at it before `fetch-nli.sh` if you want those weights. The default stays the 3-way Apache-2.0 model because the gate records `nli_contradiction` separately.

No non-commercial weight licence was selected. No licence file outside this crate was edited.
