#!/usr/bin/env bash
#   scripts/sync-version.sh 2.0.0             # sync every manifest to 2.0.0
#   scripts/sync-version.sh 2.0.0 --release   # ...and roll the changelog
# epoch=1 must never change, or pacman would see the next version as a downgrade.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

ver="${1:-}"
release=0
[[ "${2:-}" == "--release" ]] && release=1
[[ "$ver" =~ ^[1-9][0-9]*\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$ ]] || {
  echo "sync-version: '$ver' is not a release version (MAJOR.MINOR.PATCH, MAJOR >= 1, no leading zeroes)" >&2
  exit 2
}

sed -i '0,/^version = "[0-9][0-9.]*"$/s//version = "'"$ver"'"/' Cargo.toml
sed -i 's/^pkgver=.*/pkgver='"$ver"'/; s/^pkgrel=.*/pkgrel=1/' packaging/arch/PKGBUILD
if grep -q '^epoch=' packaging/arch/PKGBUILD; then
  sed -i 's/^epoch=.*/epoch=1/' packaging/arch/PKGBUILD
else
  sed -i '/^pkgrel=/a epoch=1' packaging/arch/PKGBUILD
fi
if [[ -f aur/PKGBUILD ]]; then
  sed -i 's/^pkgver=.*/pkgver='"$ver"'/; s/^pkgrel=.*/pkgrel=1/' aur/PKGBUILD
fi

python3 - "$ver" <<'PY'
import datetime, re, sys, tomllib
from pathlib import Path

ver = sys.argv[1]
root = Path.cwd()
cargo = tomllib.loads((root / "Cargo.toml").read_text())
names = set()
for member in cargo["workspace"]["members"]:
    names.add(tomllib.loads((root / member / "Cargo.toml").read_text())["package"]["name"])

lock_path = root / "Cargo.lock"
lock = lock_path.read_text()
for name in names:
    lock = re.sub(
        rf'(?m)^(name = "{re.escape(name)}"\nversion = ")[^"]*(")',
        rf'\g<1>{ver}\g<2>',
        lock,
    )
lock_path.write_text(lock)

metadata = root / "packaging/linux/dev.dusky.duskytunes.metainfo.xml"
text = metadata.read_text()
current = re.search(r'<releases>\s*<release version="([^"]+)"', text)
if current is None:
    raise SystemExit("AppStream metadata has no release list")
if current.group(1) != ver:
    text = text.replace("<releases>", f'<releases><release version="{ver}" date="{datetime.date.today().isoformat()}"/>', 1)
    metadata.write_text(text)
PY

if (( release )); then
  python3 - "$ver" <<'PY'
import datetime, sys
from pathlib import Path

ver = sys.argv[1]
p = Path("CHANGELOG.md")
s = p.read_text()
if f"## v{ver}" in s:
    raise SystemExit(0)
if "## Unreleased" not in s:
    raise SystemExit("CHANGELOG.md has no '## Unreleased' section")
today = datetime.date.today().isoformat()
p.write_text(s.replace("## Unreleased", f"## Unreleased\n\n## v{ver} - {today}", 1))
n = Path("crates/duskytunes-ui/news.md")
n.write_text(n.read_text().replace("\n## Next\n", f"\n## {ver}\n", 1))
PY
fi

echo "sync-version: $ver"
