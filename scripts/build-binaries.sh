#!/usr/bin/env bash
# Every binary a release holds, into target/release. What runs in the background all day is built
# small, which is also what it keeps in memory; the window is built for speed.
set -euo pipefail
cd "$(dirname "$0")/.."
CARGO_PROFILE_RELEASE_OPT_LEVEL=s cargo build --release --locked "$@" \
  --package duskytunesd --package duskytunes-web --package duskytunes-cli
cargo build --release --locked "$@" --package duskytunes-ui --package sync-server
