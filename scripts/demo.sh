#!/usr/bin/env bash
# One-command demo for judges: run the unit tests, then the live testnet flow.
set -euo pipefail
cd "$(dirname "$0")/.."
export TMPDIR="$HOME/workspace/.tmp"; mkdir -p "$TMPDIR"; export PATH="$HOME/.cargo/bin:$HOME/workspace/tools/stellar-cli-bin/bin:$PATH"

echo "== unit tests =="
cargo test --lib

echo "== live testnet demo =="
bash scripts/deploy_testnet.sh
