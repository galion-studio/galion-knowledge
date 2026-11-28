# Credits

The code in this directory is MIT, copyright (c) 2026 Galion Labs. The repository `LICENSE` is the licence text. This file records the other works the generator uses. It is not a licence file.

Checked 2026-11-28.

## Model

### Used

[Qwen2.5-1.5B-Instruct](https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct) and the official GGUF builds in [Qwen/Qwen2.5-1.5B-Instruct-GGUF](https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF).

- Code licence: Apache-2.0. Permissive.
- Weights licence: Apache-2.0. Permissive.
- The model card says `license: apache-2.0`. The `LICENSE` file is the Apache License 2.0. The GGUF repository says `license: apache-2.0`.
- `fetch-model.sh` downloads a GGUF into `$GALION_ROOT/models`. The weights are not committed.
- Published Q8_0 file size, from the Hugging Face tree API: 1894532128 bytes. Published config: 28 layers, 12 query heads, 2 key-value heads, hidden size 1536, `max_position_embeddings` 32768.

### Not used

[Qwen2.5-3B-Instruct](https://huggingface.co/Qwen/Qwen2.5-3B-Instruct).

- Weights licence: Qwen Research License. Restrictive. Non-commercial.
- The card says `license: other` and `license_name: qwen-research`. The `LICENSE` file is the Qwen Research License Agreement, "FOR NON-COMMERCIAL PURPOSES ONLY."
- This tool does not download it.

## Runtime

[llama.cpp](https://github.com/ggml-org/llama.cpp) tag `b12835`, commit `dc8e7ebf5b42dc2bd82c8614a9e63d5541332f46`.

- Code licence: MIT. Permissive. Copyright (c) 2023-2026 The ggml authors.
- `fetch-llama.sh` downloads the official Ubuntu CUDA 12.8 build of that commit, or builds the same commit with `-DGGML_CUDA=ON`. The source and the binary are not committed.
- JSON output is llama.cpp's JSON-schema-to-grammar sampler (`response_format.type = json_schema` on `/v1/chat/completions`). This tool does not ship its own grammar engine.
- Continuous batching, parallel slots, Flash Attention, and the Q8 KV cache are llama-server flags. See `src/serve.rs`.

NVIDIA CUDA runtime (`libcudart`), only when `fetch-llama.sh --with-cudart` is passed:

- Licence: NVIDIA Software License Agreement. Restrictive. Not MIT, Apache-2.0, BSD, or MPL.
- Not downloaded unless that flag is passed. A machine that already has the CUDA toolkit does not need it.

`nvidia-smi` is read if the NVIDIA driver on the laptop provides it. It is not vendored. If it is missing, the log says `gpu not measured`.

## Rust crates

Direct dependencies. Each crate's `Cargo.toml` `license` field is `MIT OR Apache-2.0`. Permissive. Versions are the ones `Cargo.lock` resolved.

| Crate | Licence | Role |
| --- | --- | --- |
| clap 4.5.23 | MIT OR Apache-2.0. Permissive. | command line |
| serde 1.0.229 | MIT OR Apache-2.0. Permissive. | card and draft types |
| serde_json 1.0.154 | MIT OR Apache-2.0. Permissive. | JSON |
| sha2 0.10.9 | MIT OR Apache-2.0. Permissive. | passage prefix hash |

The HTTP call to `127.0.0.1` is `std::net::TcpStream`. There is no HTTP crate.

Transitive crates in `Cargo.lock`. Each `license` field was read from that crate's `Cargo.toml`. All of them are permissive.

| Crate | Version | Licence |
| --- | --- | --- |
| anstream | 0.6.21 | MIT OR Apache-2.0 |
| anstyle | 1.0.14 | MIT OR Apache-2.0 |
| anstyle-parse | 0.2.7 | MIT OR Apache-2.0 |
| anstyle-query | 1.1.5 | MIT OR Apache-2.0 |
| anstyle-wincon | 3.0.11 | MIT OR Apache-2.0 |
| block-buffer | 0.10.4 | MIT OR Apache-2.0 |
| cfg-if | 1.0.5 | MIT OR Apache-2.0 |
| clap_builder | 4.5.23 | MIT OR Apache-2.0 |
| clap_derive | 4.5.18 | MIT OR Apache-2.0 |
| clap_lex | 0.7.7 | MIT OR Apache-2.0 |
| colorchoice | 1.0.5 | MIT OR Apache-2.0 |
| cpufeatures | 0.2.17 | MIT OR Apache-2.0 |
| crypto-common | 0.1.7 | MIT OR Apache-2.0 |
| digest | 0.10.7 | MIT OR Apache-2.0 |
| generic-array | 0.14.7 | MIT |
| heck | 0.5.0 | MIT OR Apache-2.0 |
| is_terminal_polyfill | 1.70.2 | MIT OR Apache-2.0 |
| itoa | 1.0.19 | MIT OR Apache-2.0 |
| libc | 0.2.191 | MIT OR Apache-2.0 |
| memchr | 2.8.3 | Unlicense OR MIT |
| once_cell_polyfill | 1.70.2 | MIT OR Apache-2.0 |
| proc-macro2 | 1.0.107 | MIT OR Apache-2.0 |
| quote | 1.0.47 | MIT OR Apache-2.0 |
| serde_core | 1.0.229 | MIT OR Apache-2.0 |
| serde_derive | 1.0.229 | MIT OR Apache-2.0 |
| strsim | 0.11.1 | MIT |
| syn | 2.0.119 and 3.0.10 | MIT OR Apache-2.0 |
| typenum | 1.20.1 | MIT OR Apache-2.0 |
| unicode-ident | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 |
| utf8parse | 0.2.2 | Apache-2.0 OR MIT |
| version_check | 0.9.5 | MIT OR Apache-2.0 |
| windows-link | 0.2.1 | MIT OR Apache-2.0 |
| windows-sys | 0.61.2 | MIT OR Apache-2.0 |
| zmij | 1.0.23 | MIT |

`memchr` offers the Unlicense, which is a public-domain dedication, or MIT. Both are permissive. `unicode-ident` adds the Unicode data licence to MIT OR Apache-2.0. That data licence requires attribution. It is not a non-commercial or field-of-use restriction. `version_check` writes the same dual licence as `MIT/Apache-2.0`.
