#!/usr/bin/env bash
# list.sh PROGRAM TRACE... > scripts/hot/NAME.gz: the functions that ran (see trace.c), those that run
# most often first. PROGRAM is the one the traces were made with, not stripped.
set -euo pipefail
llvm-nm -n --defined-only "$1" | awk '$2 ~ /^[tTwW]$/' > "${TMPDIR:-/tmp}/hot.$$"
trap 'rm -f "${TMPDIR:-/tmp}/hot.$$"' EXIT
python3 - "${TMPDIR:-/tmp}/hot.$$" "${@:2}" <<'P' | cat <(llvm-cxxfilt) <(zcat ${KNOWN:-/dev/null} 2>/dev/null || true) | awk '!seen[$0]++' | gzip -9n
import bisect, collections, math, sys
starts, names = [], []
for line in open(sys.argv[1]):
    at, _, name = line.split()
    starts.append(int(at, 16)); names.append(name)
often = collections.Counter()
for trace in sys.argv[2:]:
    for line in open(trace):
        at, n = line.split()
        # A place is sixteen bytes, and a function may begin inside of it.
        i = bisect.bisect_right(starts, int(at, 16) + 15) - 1
        if i >= 0: often[i] += int(n)
# Neighbours stay neighbours among those that run about as often.
for i, _ in sorted(often.items(), key=lambda x: (-int(math.log(x[1], 6)), x[0])): print(names[i])
P
