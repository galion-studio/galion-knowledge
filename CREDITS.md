# Credits

Galion Knowledge. Open projects used by the V2 site and by card generation.

## V2 site

| Project | Version | Licence | How it is used |
| --- | --- | --- | --- |
| [Eleventy](https://www.11ty.dev/) | 3 | MIT | Builds the static V2 site from `v2/`. |
| [Three.js](https://threejs.org/) | 0.161 | MIT | Vendored under `v2/src/assets/vendor/` for the knowledge orb. Licence text: `v2/src/assets/vendor/THREE-LICENSE`. |
| [Lucide](https://lucide.dev/) | 0.378 | ISC | Icon set used by the V2 pages. Licence note: `v2/src/assets/vendor/LUCIDE-LICENSE`. |
| [Python 3 standard library](https://docs.python.org/3/library/) | 3 | PSF | `v2/serve.py` and the laptop smoke census. No third-party Python packages. |

## Card generation

Checked 2026-11-28.

The runner in `tools/cardgen/run/` is original code, MIT, Copyright (c) 2026 Galion Labs, same terms as the repository `LICENSE`. No third-party source was copied into it. It links nothing. It uses the Python standard library, the Node.js standard library, bash, and `awk`. Those are the system interpreters, not packages added here.

`nvidia-smi` is sampled when the NVIDIA driver is installed. It is not vendored and not redistributed. If it is absent, GPU figures are reported as not measured.

## Models

Licences below are the Hugging Face model-card field `cardData.license`, read from `https://huggingface.co/api/models/<id>` on 2026-11-28, unless a row says the LICENSE file was read. "Permissive" here means Apache-2.0 or MIT. "Restrictive" means non-commercial or a research-only grant. Weights are never committed. C2's fetch script, when it exists, downloads them onto `G:`.

| Model | Code licence | Weights licence | Class |
| --- | --- | --- | --- |
| [Qwen/Qwen2.5-1.5B-Instruct](https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct) | Apache-2.0 (model repository) | Apache-2.0 (`license: apache-2.0`) | Permissive. Suitable default generator. |
| [HuggingFaceTB/SmolLM2-1.7B-Instruct](https://huggingface.co/HuggingFaceTB/SmolLM2-1.7B-Instruct) | Apache-2.0 | Apache-2.0 (`license: apache-2.0`) | Permissive. |
| [microsoft/Phi-3.5-mini-instruct](https://huggingface.co/microsoft/Phi-3.5-mini-instruct) | MIT (model repository, including `modeling_phi3.py`) | MIT (`license: mit`) | Permissive. |
| [microsoft/Phi-4-mini-instruct](https://huggingface.co/microsoft/Phi-4-mini-instruct) | MIT | MIT (`license: mit`) | Permissive. |
| [cross-encoder/nli-deberta-v3-small](https://huggingface.co/cross-encoder/nli-deberta-v3-small) | Apache-2.0 | Apache-2.0 (`license: apache-2.0`) | Permissive. Small NLI checker. Base [microsoft/deberta-v3-small](https://huggingface.co/microsoft/deberta-v3-small) is MIT. MNLI and SNLI are training data and are not shipped. |
| [MoritzLaurer/DeBERTa-v3-base-mnli-fever-anli](https://huggingface.co/MoritzLaurer/DeBERTa-v3-base-mnli-fever-anli) | MIT (`license: mit` on the card) | MIT | Permissive, larger than the small cross-encoder. FEVER, MNLI, and ANLI are not shipped. |
| [Qwen/Qwen2.5-3B-Instruct](https://huggingface.co/Qwen/Qwen2.5-3B-Instruct) | Qwen Research License (`license: other`, `license_name: qwen-research`) | Same file. The grant is "FOR NON-COMMERCIAL PURPOSES ONLY." | Restrictive. Do not fetch. The runner exits 2 if `CARDGEN_MODEL` names it. The swarm brief called this Apache-2.0; the model card does not. |

## Runtime

| Project | Code licence | Weights | Class |
| --- | --- | --- | --- |
| [llama.cpp](https://github.com/ggml-org/llama.cpp) (`ggml-org/llama.cpp` LICENSE, copyright 2023–2026 The ggml authors) | MIT | none in that repository | Permissive. C2 may build the CUDA server. This runner does not vendor it. |

## Sources

C1 records the licence on each passage it actually fetches. This table is the allow-list, not a claim that a file was downloaded in this change.

| Source | What to record | Class |
| --- | --- | --- |
| OpenStax textbooks | CC BY 4.0, as OpenStax publishes the books. Keep the attribution on the card. | Permissive, with attribution. |
| US government works (NASA, statistical agencies, USGS, and the same class) | Public domain when the page is a US government work. Skip a page that mixes in third-party rights. | Permissive when the page says so. |
| Project Gutenberg | The header of that file. Many texts are public domain in the United States. Some are not. | Per file. Skip a file that is not public domain. |
| PubMed Central open-access subset | The article's own licence. CC BY and CC0 are usable. CC BY-NC and other non-commercial terms are not. | Mixed. Skip non-commercial and no-derivatives. |
| arXiv | The licence printed on that paper. The default arXiv distribution terms are not a permissive content licence. | Per paper. Use it only when the paper says CC BY, CC0, or public domain. |
| Wikipedia and its mirrors | Not a source. | Rejected by the truth rules. |

A CC BY-SA passage can be stored, and a card that copies that wording keeps the share-alike duty in the source note. The runner does not relicense source text as MIT.

## Not used

No paid API, no cloud model call, and no non-commercial weight file is part of this runner. Gap-fill under `tools/gapfill/` is a different tool and is not called here.
