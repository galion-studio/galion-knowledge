#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Copyright (c) 2026 Galion Labs
#
# Install llama-server for the card generator.
#
# llama.cpp code: MIT (permissive), tag b12835, commit
# dc8e7ebf5b42dc2bd82c8614a9e63d5541332f46 (2026-11-28).
# https://github.com/ggml-org/llama.cpp
#
# Default: the official Ubuntu CUDA 12.8 build of that commit. The code in
# the archive is MIT. It dynamically links the NVIDIA CUDA runtime.
# NVIDIA's cudart licence is restrictive. It is downloaded only with
# --with-cudart.
#
# --source builds the MIT tree with the CUDA toolkit already on this machine.
#
# The binary is written under $GALION_ROOT/models and is not committed.
# Nothing is started and no port is bound.

set -euo pipefail

ROOT="${GALION_ROOT:-/mnt/g/galion}"
PIN="dc8e7ebf5b42dc2bd82c8614a9e63d5541332f46"
TAG="b12835"
DEST="${ROOT}/models/llama.cpp"
REPO_ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
MODE="prebuilt"
WITH_CUDART=0

LLAMA_URL="https://github.com/ggml-org/llama.cpp/releases/download/${TAG}/llama-${TAG}-bin-ubuntu-cuda-12.8-x64.tar.gz"
LLAMA_SHA="ad1802c4e62eb3a906234d4117bd28511eb9959c639eb0751e4de46ab9c050d7"
CUDART_URL="https://github.com/ggml-org/llama.cpp/releases/download/${TAG}/cudart-llama-${TAG}-bin-ubuntu-cuda-12.8-x64.tar.gz"
CUDART_SHA="5ab91fba6a980958260e7bbbd046c466247f4d83b0d1409cf45389d6ea38999d"

for arg in "$@"; do
  case "${arg}" in
    --prebuilt) MODE="prebuilt" ;;
    --source) MODE="source" ;;
    --with-cudart) WITH_CUDART=1 ;;
    -h|--help)
      echo "usage: fetch-llama.sh [--prebuilt|--source] [--with-cudart]"
      exit 0
      ;;
    *)
      echo "unknown argument: ${arg}" >&2
      exit 1
      ;;
  esac
done

case "${DEST}" in
  *"/v2/data/cards"*|*"/v2/shards"*|*"GALION_HORBM_KNOWLEDGE"*)
    echo "refusing to write inside the knowledge tree" >&2
    exit 1
    ;;
esac
case "${DEST}" in
  "${REPO_ROOT}"|"${REPO_ROOT}"/*)
    echo "refusing to write inside the git checkout ${REPO_ROOT}" >&2
    exit 1
    ;;
esac

if ! command -v curl >/dev/null 2>&1 || ! command -v sha256sum >/dev/null 2>&1; then
  echo "curl and sha256sum are required" >&2
  exit 2
fi

download() {
  local url="$1" sha="$2" dest="$3"
  local tmp="${dest}.partial"
  echo "downloading ${url}"
  if ! curl --fail --location --retry 5 --retry-delay 2 --retry-all-errors \
    --continue-at - \
    --user-agent "galion-cardgen/0.1" \
    --output "${tmp}" \
    "${url}"; then
    echo "download failed: ${url}" >&2
    exit 2
  fi
  if ! echo "${sha}  ${tmp}" | sha256sum -c -; then
    rm -f "${tmp}"
    echo "sha256 mismatch, partial file removed" >&2
    exit 3
  fi
  mv "${tmp}" "${dest}"
}

have_cudart() {
  if [[ -n "${CUDA_PATH:-}" && -e "${CUDA_PATH}/lib64/libcudart.so" ]]; then
    return 0
  fi
  if compgen -G "/usr/local/cuda/lib64/libcudart.so*" >/dev/null; then
    return 0
  fi
  if compgen -G "${DEST}/lib/libcudart.so*" >/dev/null; then
    return 0
  fi
  if command -v ldconfig >/dev/null 2>&1 && ldconfig -p 2>/dev/null | grep -q libcudart; then
    return 0
  fi
  return 1
}

write_wrapper() {
  local real="$1"
  mkdir -p "${DEST}"
  cat > "${DEST}/llama-server" <<EOF
#!/bin/sh
export LD_LIBRARY_PATH="${DEST}/lib\${LD_LIBRARY_PATH:+:\$LD_LIBRARY_PATH}"
exec "${real}" "\$@"
EOF
  chmod +x "${DEST}/llama-server"
  printf '%s %s\n' "${TAG}" "${PIN}" > "${DEST}/VERSION"
}

if [[ "${MODE}" == "source" ]]; then
  if ! command -v git >/dev/null 2>&1 || ! command -v cmake >/dev/null 2>&1 || ! command -v nvcc >/dev/null 2>&1; then
    echo "git, cmake, and nvcc are required for --source" >&2
    exit 2
  fi
  SRC="${ROOT}/models/llama.cpp-src"
  BUILD="${ROOT}/models/llama.cpp-build"
  mkdir -p "${ROOT}/models"
  if [[ ! -d "${SRC}/.git" ]]; then
    git clone --filter=blob:none "https://github.com/ggml-org/llama.cpp" "${SRC}"
  fi
  git -C "${SRC}" fetch --depth 1 origin "${PIN}"
  git -C "${SRC}" checkout --detach "${PIN}"
  cmake -S "${SRC}" -B "${BUILD}" -DGGML_CUDA=ON -DLLAMA_CURL=OFF -DCMAKE_BUILD_TYPE=Release
  cmake --build "${BUILD}" --target llama-server -j "$(nproc)"
  REAL="$(find "${BUILD}" -type f -name llama-server -perm -u+x -print -quit)"
  if [[ -z "${REAL}" ]]; then
    echo "build finished but llama-server was not found" >&2
    exit 3
  fi
  write_wrapper "${REAL}"
  echo "ready ${DEST}/llama-server"
  exit 0
fi

mkdir -p "${DEST}/pkg"
TAR="${DEST}/pkg/llama-${TAG}-bin-ubuntu-cuda-12.8-x64.tar.gz"
download "${LLAMA_URL}" "${LLAMA_SHA}" "${TAR}"
rm -rf "${DEST}/pkg/llama"
mkdir -p "${DEST}/pkg/llama"
tar -xzf "${TAR}" -C "${DEST}/pkg/llama"
REAL="$(find "${DEST}/pkg/llama" -type f -name llama-server -print -quit)"
if [[ -z "${REAL}" ]]; then
  echo "archive has no llama-server" >&2
  exit 3
fi
chmod +x "${REAL}"

if [[ "${WITH_CUDART}" -eq 1 ]]; then
  echo "cudart is the NVIDIA CUDA runtime redistributable."
  echo "Licence: NVIDIA Software License Agreement (restrictive, not MIT/Apache/BSD/MPL)."
  CTAR="${DEST}/pkg/cudart-llama-${TAG}-bin-ubuntu-cuda-12.8-x64.tar.gz"
  download "${CUDART_URL}" "${CUDART_SHA}" "${CTAR}"
  rm -rf "${DEST}/pkg/cudart"
  mkdir -p "${DEST}/pkg/cudart" "${DEST}/lib"
  tar -xzf "${CTAR}" -C "${DEST}/pkg/cudart"
  find "${DEST}/pkg/cudart" -type f \( -name 'libcudart.so*' -o -name 'libcublas.so*' -o -name 'libcublasLt.so*' \) -exec cp -a {} "${DEST}/lib/" \;
fi

write_wrapper "${REAL}"

if have_cudart; then
  echo "ready ${DEST}/llama-server"
  exit 0
fi

echo "llama.cpp MIT binary is at ${DEST}/llama-server" >&2
echo "libcudart was not found. The NVIDIA CUDA runtime licence is restrictive." >&2
echo "If you accept that licence, run: bash tools/cardgen/gen/fetch-llama.sh --with-cudart" >&2
echo "Or install the CUDA toolkit and run: bash tools/cardgen/gen/fetch-llama.sh --source" >&2
exit 2
