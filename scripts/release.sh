#!/usr/bin/env bash
#   scripts/release.sh            # show the current and next version + the plan
#   scripts/release.sh --write    # additionally apply the bump to the working
#                                 # tree for review (no commit, tag or push)
set -euo pipefail

here="$(cd "$(dirname "$0")/.." && pwd)"
cd "$here"

write=0
[[ "${1:-}" == "--write" ]] && write=1

cur="$(sed -n 's/^version = "\([0-9.]*\)"/\1/p' Cargo.toml | head -1)"
next="$(scripts/next-version.sh)"

echo "current source version : $cur"
echo "next release version   : $next"
echo
echo "A push to the default branch will reserve v$next, build the Arch package"
echo "and source tarball, and publish the GitHub release. Nothing is pushed here."

if (( write )); then
  echo
  echo "applying v$next to the working tree for review (not committing)..."
  scripts/sync-version.sh "$next" --release
  echo "review the diff, then commit and push to release (CI owns the tag)."
fi
