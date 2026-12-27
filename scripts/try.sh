#!/usr/bin/env bash
# Try the build in this source tree without installing it. The installed Duskytunes is stopped
# first and started again when you press Ctrl+C. Both use the same library and settings.
#   ./scripts/try.sh            builds what has changed, then starts it
#   ./scripts/try.sh FOLDER     starts the binaries in that folder
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ $# -eq 0 ]]; then
  # The first time takes a few minutes, later ones seconds.
  nice cargo build --profile quick --locked \
    -p duskytunesd -p duskytunes-web -p duskytunes-cli -p duskytunes-ui
fi
dir="${1:-target/quick}"
[[ -d "$dir" ]] || { echo "There is no folder $dir. Is it spelled right?" >&2; exit 1; }
bin="$(realpath "$dir")"
for b in duskytunesd duskytunes-web duskytunes-ui; do
  [[ -x "$bin/$b" ]] || { echo "$bin/$b is missing. Build it with ./scripts/build-binaries.sh" >&2; exit 1; }
done
daemon=
window=
back() {
  trap - EXIT INT TERM
  for p in $window $daemon; do
    kill "$p" 2>/dev/null || true
    wait "$p" 2>/dev/null || true
  done
  systemctl --user start duskytunesd.socket duskytunesd.service 2>/dev/null || true
  echo "Back to the installed Duskytunes."
}
trap back EXIT
trap 'exit 130' INT TERM
pkill -u "$(id -u)" -x duskytunes-ui 2>/dev/null || true
systemctl --user stop duskytunesd.socket duskytunesd.service 2>/dev/null || true
pkill -u "$(id -u)" -x duskytunesd 2>/dev/null || true
sock="${XDG_RUNTIME_DIR:?}/duskytunes/duskytunesd.sock"
rm -f "$sock"
"$bin/duskytunesd" &
daemon=$!
for _ in $(seq 100); do [[ -S "$sock" ]] && break; sleep 0.1; done
echo "Trying $bin. Press Ctrl+C here to go back."
"$bin/duskytunes-ui" &
window=$!
wait "$window" || true
