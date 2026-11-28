#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Copyright (c) 2026 Galion Labs
#
# Download the NLI checkpoint and ONNX Runtime onto G:, then export ONNX.
# Does not start a server. Does not write into the git checkout.
# Weights stay under the destination, which is gitignored when it is inside
# this crate and is outside the repo when it is on /mnt/g.

set -euo pipefail

DEST="${1:-${GALION_KNOWLEDGE_GEN:-/mnt/g/galion/knowledge-gen}/models/nli}"
MODEL="${GALION_NLI_MODEL:-cross-encoder/nli-deberta-v3-xsmall}"
ROOT="$(cd "$(dirname "$0")" && pwd)"

mkdir -p "$DEST"
export HF_HOME="${HF_HOME:-$DEST/hf-cache}"
export HF_HUB_DISABLE_TELEMETRY=1
export TRANSFORMERS_OFFLINE="${TRANSFORMERS_OFFLINE:-0}"

if [[ "${GALION_NLI_FORCE:-0}" != "1" && -f "$DEST/tokenizer.json" && -f "$DEST/config.json" ]] \
  && { [[ -f "$DEST/model.onnx" || -f "$DEST/onnx/model.onnx" ]]; } \
  && [[ -n "$(find "$DEST" -name 'libonnxruntime.so' -print -quit 2>/dev/null || true)" ]]; then
  echo "fetch-nli: already present at $DEST"
  exit 0
fi

if ! python3 -m venv "$DEST/venv"; then
  echo "fetch-nli: python3 -m venv failed. Install python3-venv and run again." >&2
  exit 1
fi

"$DEST/venv/bin/pip" install --upgrade pip
"$DEST/venv/bin/pip" install \
  "onnxruntime-gpu==1.31.0" \
  "transformers" \
  "optimum[onnxruntime]" \
  "onnx" \
  "torch"

mkdir -p "$DEST/ort"
found=0
while IFS= read -r lib; do
  cp -a "$lib" "$DEST/ort/"
  found=1
done < <(find "$DEST/venv" -name 'libonnxruntime*.so*' -o -name 'libonnxruntime.so' | sort -u)
if [[ "$found" -ne 1 ]]; then
  echo "fetch-nli: onnxruntime-gpu did not unpack libonnxruntime.so" >&2
  exit 1
fi

# NVIDIA wheels shipped as dependencies of onnxruntime-gpu. The CUDA provider
# loads them from LD_LIBRARY_PATH.
while IFS= read -r lib; do
  cp -a "$lib" "$DEST/ort/" || true
done < <(find "$DEST/venv" -name 'libcudart.so*' -o -name 'libcublas.so*' -o -name 'libcublasLt.so*' -o -name 'libcurand.so*' -o -name 'libcudnn.so*' | sort -u)

"$DEST/venv/bin/python" "$ROOT/export_nli.py" --dest "$DEST" --model "$MODEL"

so="$(find "$DEST/ort" -name 'libonnxruntime.so' -print -quit)"
if [[ -z "$so" ]]; then
  echo "fetch-nli: libonnxruntime.so missing after copy" >&2
  exit 1
fi
if [[ ! -f "$DEST/model.onnx" && ! -f "$DEST/onnx/model.onnx" ]]; then
  echo "fetch-nli: export did not write model.onnx" >&2
  exit 1
fi
if [[ ! -f "$DEST/tokenizer.json" || ! -f "$DEST/config.json" ]]; then
  echo "fetch-nli: export did not write tokenizer.json and config.json" >&2
  exit 1
fi

{
  echo "export ORT_DYLIB_PATH=$(printf '%q' "$so")"
  echo "export LD_LIBRARY_PATH=$(printf '%q' "$DEST/ort")\${LD_LIBRARY_PATH:+:\$LD_LIBRARY_PATH}"
} > "$DEST/env.sh"

{
  echo "model=$MODEL"
  "$DEST/venv/bin/pip" show onnxruntime-gpu transformers optimum onnx torch
} > "$DEST/VERSIONS.txt"

echo "fetch-nli: wrote $DEST"
echo "source $(printf '%q' "$DEST/env.sh")"
exit 0
