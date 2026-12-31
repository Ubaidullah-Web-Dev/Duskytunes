#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
hot=(-- "-Clinker=$PWD/scripts/hot/hot-cc")

CARGO_PROFILE_RELEASE_OPT_LEVEL=s cargo build --release --locked "$@" \
  --package duskytunes-web --package duskytunes-cli
CARGO_PROFILE_RELEASE_OPT_LEVEL=s cargo rustc --release --locked "$@" \
  --package duskytunesd --bin duskytunesd "${hot[@]}"
cargo build --release --locked "$@" --package sync-server
cargo rustc --release --locked "$@" --package duskytunes-ui --bin duskytunes-ui "${hot[@]}"
