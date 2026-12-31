#!/usr/bin/env bash
# order.sh PROGRAM LIST: the linker's names of the functions in LIST, for --symbol-ordering-file.
set -euo pipefail
names=$(mktemp)
trap 'rm -f "$names"' EXIT
llvm-nm --defined-only "$1" | awk '$2 ~ /^[tTwW]$/ { print $3 }' > "$names"
paste -d '\t' <(llvm-cxxfilt < "$names") "$names" |
  awk -F '\t' 'NR == FNR { all[$1] = all[$1] $2 "\n"; next } $0 in all { printf "%s", all[$0]; delete all[$0] }' \
    - <(zcat "$2")
