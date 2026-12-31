#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

if [[ -n "$(git status --porcelain --untracked-files=normal)" ]]; then
  echo "source release: commit the source first; refusing to label an older HEAD with the working-tree version" >&2
  exit 1
fi

ver="$(sed -n 's/^version = "\([0-9.]*\)"/\1/p' Cargo.toml | head -1)"
out="${1:-$root/duskytunes-$ver.tar.gz}"

"$root/scripts/release-check.sh"

git archive --format=tar --prefix="duskytunes-$ver/" HEAD | gzip -n > "$out"
( cd "$(dirname "$out")" && sha256sum "$(basename "$out")" > "$(basename "$out").sha256" )
printf 'Created %s (+ .sha256)\n' "$out"
