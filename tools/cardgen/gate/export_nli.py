# SPDX-License-Identifier: MIT
# Copyright (c) 2026 Galion Labs
"""Export the NLI checkpoint to ONNX. Run on the laptop, not in CI."""

import argparse
from pathlib import Path


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--dest", required=True)
    parser.add_argument(
        "--model",
        default="cross-encoder/nli-deberta-v3-xsmall",
    )
    args = parser.parse_args()
    dest = Path(args.dest)
    dest.mkdir(parents=True, exist_ok=True)
    from optimum.onnxruntime import ORTModelForSequenceClassification
    from transformers import AutoTokenizer

    tokenizer = AutoTokenizer.from_pretrained(args.model)
    model = ORTModelForSequenceClassification.from_pretrained(args.model, export=True)
    model.save_pretrained(dest)
    tokenizer.save_pretrained(dest)
    print(f"exported {args.model} to {dest}")


if __name__ == "__main__":
    main()
