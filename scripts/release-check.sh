#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

fail=0
say() { printf '[%s] %s\n' "$1" "$2"; }

say check 'release identity'
# One version everywhere: the Cargo workspace is the source (scripts/sync-version.sh writes it).
ver="$(sed -n 's/^version = "\([0-9.]*\)"/\1/p' Cargo.toml | head -1)"
[[ -n "$ver" ]] || { say FAIL 'workspace version missing from Cargo.toml'; fail=1; }

say check 'private keys and private endpoints'
# Scan versioned/unignored source, not makepkg trees or generated frontend output.
# A generic /home/... literal is not evidence of a secret (tests use portable
# file-URL fixtures); check actual private-key markers and private service hosts.
if git ls-files --cached --others --exclude-standard -z \
  | while IFS= read -r -d '' file; do
      if [[ -f "$file" ]]; then printf '%s\0' "$file"; fi
    done \
  | xargs -0 -r grep -nIE --exclude='release-check.sh' \
    '(BEGIN (RSA|OPENSSH|EC) PRIVATE KEY|[A-Za-z0-9-]+\.ts\.net)'; then
  say FAIL 'private key or private endpoint found'
  fail=1
fi


say check 'Rust model invariants'
python scripts/check-source-shapes.py
python scripts/check-rust-structure.py

say check 'release interface invariants'
python3 scripts/check-release-invariants.py || fail=1

say check 'JSON/TOML parse'
python - <<'PY'
import json, tomllib
from pathlib import Path
root=Path('.')
for p in root.rglob('*.json'):
    if any(x in p.parts for x in ('.git','target','build')): continue
    json.loads(p.read_text())
for p in root.rglob('*.toml'):
    if any(x in p.parts for x in ('.git','target','build')): continue
    tomllib.loads(p.read_text())
print('JSON/TOML: OK')
PY

say check 'every shipped skin passes duskytunes-cli skin check'
if command -v cargo >/dev/null 2>&1; then
  cargo build -q -p duskytunes-cli
  for d in skins/*/; do
    [ -f "${d}skin.json" ] || continue
    ./target/debug/duskytunes-cli skin check "$d" >/dev/null \
      || { say FAIL "skin ${d} fails validation"; fail=1; }
  done
else
  say skip 'cargo unavailable; skin validation not run'
fi

if [[ "${DUSKYTUNES_STATIC_ONLY:-0}" == "1" ]]; then
  # Package builders compile once afterwards: no full cargo-test compile on an end-user machine.
  say skip 'static-only package preflight; compiler checks run by build-package.sh'
else
  if command -v cargo >/dev/null 2>&1; then
    say check 'Rust format and tests'
    cargo fmt --all -- --check
    cargo test --workspace
  else
    say skip 'cargo unavailable; Rust compiler checks not run'
  fi
fi

if command -v git >/dev/null 2>&1 && git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
  git diff --check
fi

(( fail == 0 )) || exit 1
say ok 'release checks completed'
