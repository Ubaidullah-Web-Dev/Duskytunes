#!/usr/bin/env bash
# Every binary a release holds, into target/release. What runs in the background all day is built
# small, which is also what it keeps in memory; the window is built for speed.
set -euo pipefail
cd "$(dirname "$0")/.."
# The two programs that stay open are linked with what runs side by side, so less has to be in memory.
hot=(-- "-Clinker=$PWD/scripts/hot/hot-cc")

CARGO_PROFILE_RELEASE_OPT_LEVEL=s cargo build --release --locked "$@" \
  --package duskytunes-web --package duskytunes-cli
CARGO_PROFILE_RELEASE_OPT_LEVEL=s cargo rustc --release --locked "$@" \
  --package duskytunesd --bin duskytunesd "${hot[@]}"
cargo build --release --locked "$@" --package sync-server
cargo rustc --release --locked "$@" --package duskytunes-ui --bin duskytunes-ui "${hot[@]}"
