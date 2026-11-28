#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Copyright (c) 2026 Galion Labs
#
# Download one Qwen2.5-1.5B-Instruct GGUF to $GALION_ROOT/models.
# Weights licence: Apache-2.0 (permissive). The file is not committed.
# Qwen2.5-3B-Instruct is the Qwen Research License (non-commercial). This
# script does not download it.
#
# Hashes are the Hugging Face LFS oids for
# https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF
# read on 2026-11-28. Default quant is q8_0.

set -euo pipefail

ROOT="${GALION_ROOT:-/mnt/g/galion}"
QUANT="${1:-q8_0}"
DEST_DIR="${ROOT}/models"
REPO_ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"

case "${DEST_DIR}" in
  *"/v2/data/cards"*|*"/v2/shards"*|*"GALION_HORBM_KNOWLEDGE"*)
    echo "refusing to store weights inside the knowledge tree" >&2
    exit 1
    ;;
esac
case "${DEST_DIR}" in
  "${REPO_ROOT}"|"${REPO_ROOT}"/*)
    echo "refusing to store weights inside the git checkout ${REPO_ROOT}" >&2
    exit 1
    ;;
esac

if ! command -v curl >/dev/null 2>&1 || ! command -v sha256sum >/dev/null 2>&1; then
  echo "curl and sha256sum are required" >&2
  exit 2
fi

case "${QUANT}" in
  q8_0)
    FILE="qwen2.5-1.5b-instruct-q8_0.gguf"
    SHA="d7efb072e7724d25048a4fda0a3e10b04bdef5d06b1403a1c93bd9f1240a63c8"
    ;;
  q6_k)
    FILE="qwen2.5-1.5b-instruct-q6_k.gguf"
    SHA="e16d94f3b1eb243f6f6be9eee51090ef5dfd741324394fd5b6e0e425c33df5c7"
    ;;
  q5_k_m)
    FILE="qwen2.5-1.5b-instruct-q5_k_m.gguf"
    SHA="b46661073c18e5b56a41fa320975f866a00def1ff08feef4718e013258896f8c"
    ;;
  q4_k_m)
    FILE="qwen2.5-1.5b-instruct-q4_k_m.gguf"
    SHA="6a1a2eb6d15622bf3c96857206351ba97e1af16c30d7a74ee38970e434e9407e"
    ;;
  *)
    echo "usage: fetch-model.sh [q8_0|q6_k|q5_k_m|q4_k_m]" >&2
    exit 1
    ;;
esac

mkdir -p "${DEST_DIR}"
DEST="${DEST_DIR}/${FILE}"
URL="https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF/resolve/main/${FILE}"

if [[ -f "${DEST}" ]]; then
  if echo "${SHA}  ${DEST}" | sha256sum -c -; then
    echo "already present ${DEST}"
    exit 0
  fi
  echo "existing file failed sha256, downloading again" >&2
  rm -f "${DEST}"
fi

TMP="${DEST}.partial"
echo "downloading ${URL}"
if ! curl --fail --location --retry 5 --retry-delay 2 --retry-all-errors \
  --continue-at - \
  --user-agent "galion-cardgen/0.1" \
  --output "${TMP}" \
  "${URL}"; then
  echo "download failed" >&2
  exit 2
fi

if ! echo "${SHA}  ${TMP}" | sha256sum -c -; then
  rm -f "${TMP}"
  echo "sha256 mismatch, partial file removed" >&2
  exit 3
fi
mv "${TMP}" "${DEST}"
echo "ready ${DEST}"
exit 0
