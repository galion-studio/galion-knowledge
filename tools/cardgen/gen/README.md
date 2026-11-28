# cardgen

Draft Knowledge V2 cards from source passages on the laptop GPU.

The model is only allowed to pick sentence numbers. llama-server constrains that reply with its JSON schema. The card JSON is built here. The quote text is copied from the passage. A claim that does not survive that check is a miss, and the miss line answers exactly `I don't know.` Provenance (URL, author, date, evidence) is taken from the source line. Evidence on a sourced draft stays `weak`, because one passage is not two independent sources.

This crate is not a workspace member. The repository root `Cargo.toml` is left alone. Nothing in this tool binds a port unless you run `cardgen serve` or `cardgen generate --spawn`. Both bind `127.0.0.1` only. Ports `7881` and `7882` are refused. Cards are written under `$GALION_ROOT/knowledge-gen/shards/` (default `/mnt/g/galion/knowledge-gen/shards/`). Paths containing `v2/data/cards`, `v2/shards`, or `GALION_HORBM_KNOWLEDGE` are refused.

Weights, the llama.cpp binary, and the generated cards are not committed. Licences are in [CREDITS.md](CREDITS.md).

## Source line

C1 writes `sources/<shard>.jsonl`. Shard file names are lowercase stems such as `000`. A line is one topic in schema `galion-cardgen-source/1`:

```json
{"schema":"galion-cardgen-source/1","status":"ok","topic_id":"cell","category":"biology","passages":[{"passage_id":"openstax-bio-c04-p012","title":"Biology 2e","url":"https://openstax.org/books/biology-2e","author":"OpenStax","date":"2020","accessed":"2026-11-28","licence":"CC-BY-4.0","source_class":"primary","text":"The passage the card may quote."}]}
```

`status` is `ok`, `miss`, or `error`. Miss and error topics are not sent to the model; the generator records `I don't know.` Licence sits on each passage. A flat passage line, with `text` or `passage` and `licence` or `license`, is still accepted. A Wikipedia host is not sent to the model. The passage is cut to 6000 characters before the split. Spans in the card are UTF-8 byte offsets into that prefix. `passage_sha256` is the hash of the prefix.

A claim is one or more whole chosen sentences. It is not cut mid-sentence. Title and summary words that are not in those sentences are dropped, and the claim becomes the sentences themselves. Figure captions and list fragments are not candidates.

## What the GPU runs

`llama-server` (llama.cpp, MIT) with continuous batching, Flash Attention, Q8 KV cache, and every layer on the GPU. The default shape is 8 slots of 4096 tokens. That product is 32768, the published `max_position_embeddings` of Qwen2.5-1.5B-Instruct. Asking for more slots shrinks the per-slot context so the pool stays inside that published length.

The default weights are `Qwen2.5-1.5B-Instruct` Q8_0 (Apache-2.0). The file is 1894532128 bytes. Q8 is the default because the card has to copy spans, and the file still leaves room for the slots on an 8 GB card. `q6_k`, `q5_k_m`, and `q4_k_m` are optional arguments to `fetch-model.sh`. Qwen2.5-3B-Instruct is not used: its weights are the non-commercial Qwen Research License.

Tokens per second come from llama-server's `timings` object. GPU figures come from `nvidia-smi`. If either is missing, the log says `not measured`.

## Laptop commands

Run these in WSL, from the `galion-knowledge` checkout. They do not start a listener until `serve` or `--spawn`.

```bash
cd /mnt/g/galion/galion-knowledge
git fetch origin cursor/cards-gpu-1b19
git checkout cursor/cards-gpu-1b19

cargo check --tests --manifest-path tools/cardgen/gen/Cargo.toml

cargo test --manifest-path tools/cardgen/gen/Cargo.toml

bash tools/cardgen/gen/fetch-model.sh
bash tools/cardgen/gen/fetch-llama.sh
bash tools/cardgen/gen/fetch-llama.sh --with-cudart

cargo run --manifest-path tools/cardgen/gen/Cargo.toml -- generate \
  --sources /mnt/g/galion/knowledge-gen/sources \
  --out /mnt/g/galion/knowledge-gen/shards \
  --dry-run

cargo run --manifest-path tools/cardgen/gen/Cargo.toml --release -- generate \
  --sources /mnt/g/galion/knowledge-gen/sources \
  --out /mnt/g/galion/knowledge-gen/shards \
  --shard 000 \
  --spawn \
  --slots 8

cargo run --manifest-path tools/cardgen/gen/Cargo.toml --release -- generate \
  --sources /mnt/g/galion/knowledge-gen/sources \
  --out /mnt/g/galion/knowledge-gen/shards \
  --slots 8

python3 tools/cardgen/gen/check-spans.py \
  --sources /mnt/g/galion/knowledge-gen/sources \
  --shards /mnt/g/galion/knowledge-gen/shards
```

`--with-cudart` is a separate choice. The NVIDIA CUDA runtime licence is restrictive. Skip that command when `libcudart` is already on the machine. `fetch-llama.sh` exits 2 in that case and tells you which command is left.

To leave the server up yourself:

```bash
cargo run --manifest-path tools/cardgen/gen/Cargo.toml --release -- serve
```

That listens on `127.0.0.1:18080` until Ctrl-C. A second terminal runs `generate` without `--spawn`.

`GALION_ROOT` overrides `/mnt/g/galion`. `GALION_LLAMA_SERVER` overrides the binary path.

## Exit codes

`cargo test --manifest-path tools/cardgen/gen/Cargo.toml`

- 0: the quote, schema, host, and argument checks passed. No server was started.
- not 0: a check failed.

`fetch-model.sh`

- 0: the GGUF is at `/mnt/g/galion/models/` and the sha256 matched.
- 1: bad quant name, or the destination was inside the git checkout or the knowledge tree.
- 2: download failed, or `curl` / `sha256sum` is missing.
- 3: sha256 mismatch. The partial file is removed.

`fetch-llama.sh`

- 0: `/mnt/g/galion/models/llama.cpp/llama-server` is ready and `libcudart` was found.
- 1: bad argument, or the destination was inside the git checkout or the knowledge tree.
- 2: download failed, a build tool or `nvcc` is missing, or the MIT binary is in place but `libcudart` is not. The message names `--with-cudart` or `--source`.
- 3: sha256 mismatch, or the archive/build did not contain `llama-server`.

`cardgen generate --dry-run`

- 0: every line parsed. Prints `would_call` and `would_miss`. Writes nothing and connects to nothing.
- 1: a line breaks the contract, the shard is missing, or the output path is inside the knowledge tree.

`cardgen generate` and `cardgen serve`

- 0: every passage became a card or a `misses.jsonl` line whose `answer` is exactly `I don't know.`. `serve` also exits 0 when llama-server itself exits 0.
- 1: refused host, port, slots, or output path. `7881` and `7882` are refused.
- 2: model or `llama-server` missing, or `/health` did not report ok. Nothing else was bound.
- 3: the server failed mid-run, or a file could not be written. Cards and misses already written are kept. Run the same command again. A failed request is not recorded as `I don't know.`

`check-spans.py`

- 0: every card span is a byte slice of the sent passage prefix, and every miss answer is exactly `I don't know.`
- 1: a card or a miss line failed.
- 2: the sources or shards path is missing.

## PASS

All of these are true:

1. `cargo test --manifest-path tools/cardgen/gen/Cargo.toml` exits 0.
2. `fetch-model.sh` and `fetch-llama.sh` exit 0.
3. `generate` on the shard directory exits 0.
4. `check-spans.py` exits 0.
5. `/mnt/g/galion/knowledge-gen/shards/gen.log` contains `predicted_tokens_per_s_mean=` and `gpu_util_pct_mean=`. Each value is a number from that run, or the words `not measured`.

No VM number is a result. The log on this machine is the measurement.
