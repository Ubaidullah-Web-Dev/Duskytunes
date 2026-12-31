#!/usr/bin/env bash
#   scripts/next-version.sh            # read tags from git
#   DUSKYTUNES_TAGS="v1.0.0" scripts/next-version.sh   # smoke a rollover, no git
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
