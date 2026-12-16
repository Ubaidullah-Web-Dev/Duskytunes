#!/usr/bin/env bash
# Print the next Duskytunes release version, computed purely from the published
# git tags. This is the single source of truth for the version ledger; the
# release workflow calls it to reserve the next version, and it is safe to run
# locally to preview the next number.
#
#   scripts/next-version.sh            # read tags from git
#   DUSKYTUNES_TAGS="v1.0.0" scripts/next-version.sh   # smoke a rollover, no git
#
# The scheme:
# Releases are MAJOR.MINOR.0 and each one bumps MINOR within the newest MAJOR line:
# v1.0.0, v1.1.0, v1.2.0, then v2.0.0 (a major cut by hand), v2.1.0, v2.2.0, ...
# A new MAJOR is never computed: cut it with `scripts/sync-version.sh X.0.0 --release`
# and tag it; from then on this continues that line.
set -euo pipefail

if [[ -n "${DUSKYTUNES_TAGS+x}" ]]; then
  tags="$DUSKYTUNES_TAGS"
else
  tags="$(git tag -l 'v[0-9]*')"
fi

best_major=0
best_minor=-1
for t in $tags; do
  if [[ "$t" =~ ^v([1-9][0-9]*)\.(0|[1-9][0-9]*)(\.(0|[1-9][0-9]*))?$ ]]; then
    major="${BASH_REMATCH[1]}"
    minor="${BASH_REMATCH[2]}"
    if (( major > best_major || (major == best_major && minor > best_minor) )); then
      best_major="$major"
      best_minor="$minor"
    fi
  fi
done

if (( best_major == 0 )); then
  echo "1.0.0"
  exit 0
fi

echo "$best_major.$(( best_minor + 1 )).0"
