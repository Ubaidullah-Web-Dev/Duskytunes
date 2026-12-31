#!/usr/bin/env bash
# Builds the pacman package from this checkout into dist/ (or $1). Without an Arch host:
#   docker run --rm -v "$PWD:/src" -w /src archlinux:latest scripts/build-arch-package.sh
# The asset name has no epoch because the updater reads it, but the package keeps epoch=1 forever.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="${1:-$ROOT/dist}"

if [[ "$(id -u)" -eq 0 ]]; then
  pacman -Syu --noconfirm --needed base-devel git sudo
  id builder >/dev/null 2>&1 || useradd -m builder
  printf 'builder ALL=(ALL) NOPASSWD: /usr/bin/pacman\n' > /etc/sudoers.d/builder
  chmod 440 /etc/sudoers.d/builder
  chown -R builder:builder "$ROOT"
  install -d -o builder -g builder "$OUT"
  exec sudo -u builder -H bash "${BASH_SOURCE[0]}" "$OUT"
fi

command -v makepkg >/dev/null || { echo "makepkg not found (run on Arch or in archlinux:latest)" >&2; exit 1; }

VERSION="$(sed -n 's/^version = "\([0-9.]*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)"
[[ -n "$VERSION" ]] || { echo "could not read version from Cargo.toml" >&2; exit 1; }
EPOCH="$(sed -n 's/^epoch=\([0-9][0-9]*\)$/\1/p' "$ROOT/packaging/arch/PKGBUILD" | head -1)"
WANT="duskytunes-${EPOCH:+$EPOCH:}${VERSION}-1-x86_64.pkg.tar.zst"
CONTRACT="duskytunes-${VERSION}-1-x86_64.pkg.tar.zst"

cd "$ROOT/packaging/arch"

built=""
while IFS= read -r p; do
  [[ "$(basename "$p")" == "$WANT" ]] && { built="$p"; break; }
done < <(makepkg --packagelist)
if [[ -z "$built" ]]; then
  echo "makepkg will not produce the client contract asset '$CONTRACT'" >&2
  echo "(pkgver must equal Cargo.toml's $VERSION, pkgrel must be 1, epoch must be 1)" >&2
  exit 1
fi
name="$CONTRACT"

makepkg --clean --cleanbuild --syncdeps --noconfirm --nocheck

[[ -f "$built" ]] || { echo "expected package not produced: $built" >&2; exit 1; }
"$ROOT/scripts/check-glibc.sh" "$built"

mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)"
cp -f "$built" "$OUT/$name"
( cd "$OUT" && sha256sum "$name" > "$name.sha256" )

echo "built $OUT/$name"
cat "$OUT/$name.sha256"
