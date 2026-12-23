#!/bin/bash
# Isolated visual test rig: a nested headless weston (own Wayland socket, invisible, cannot touch
# the desktop shell) hosting one Duskytunes window per NAME.
#   scripts/dev/duskytest.sh up                    start the compositor (socket "duskytest")
#   scripts/dev/duskytest.sh run NAME [binary]     launch a window; prints its pid
#   scripts/dev/duskytest.sh ctl NAME 'cmd args'   send a control command (App::ctl in app.rs)
#   scripts/dev/duskytest.sh shot NAME out.png     capture the compositor (1920x1080, upright)
#   scripts/dev/duskytest.sh down                  stop everything this script started
# NEVER add outputs to the live Hyprland session for this (it crashes the shell).
set -u
export XDG_RUNTIME_DIR=${XDG_RUNTIME_DIR:-/run/user/$(id -u)}
SOCK=duskytest
RUN="$XDG_RUNTIME_DIR/duskytunes"
PIDS="$RUN/duskytest.pids"
mkdir -p "$RUN"
case ${1:-} in
  up)
    [ -S "$XDG_RUNTIME_DIR/$SOCK" ] && { echo "already up"; exit 0; }
    setsid weston --backend=headless --renderer=gl --width=1920 --height=1080 --socket=$SOCK --idle-time=0 --no-config --debug > "/tmp/weston-$SOCK.log" 2>&1 &
    echo $! >> "$PIDS"
    for _ in $(seq 1 40); do [ -S "$XDG_RUNTIME_DIR/$SOCK" ] && break; sleep 0.25; done
    echo "weston on $SOCK";;
  run)
    NAME=$2; BIN=${3:-$(cd "$(dirname "$0")/../.." && pwd)/target/release/duskytunes-ui}
    unset DISPLAY HYPRLAND_INSTANCE_SIGNATURE
    export WAYLAND_DISPLAY=$SOCK DUSKYTUNES_WINDOW_TITLE="DuskyTest-$NAME" DUSKYTUNES_CTL="$RUN/ctl-$NAME.sock"
    setsid "$BIN" > "/tmp/duskytest-$NAME.log" 2>&1 &
    echo $! | tee -a "$PIDS";;
  ctl)
    printf "%s\n" "$3" | socat -t 1 - "UNIX-CONNECT:$RUN/ctl-$2.sock";;
  shot)
    OUT=$3; T=$(mktemp -d)
    (cd "$T" && WAYLAND_DISPLAY=$SOCK weston-screenshooter >/dev/null 2>&1)
    F=$(ls "$T"/*.png | head -1)
    python3 -c "from PIL import Image; Image.open('$F').convert('RGB').save('$OUT')"
    rm -rf "$T"; echo "$OUT";;
  down)
    # Newest first: windows, then the compositor.
    [ -f "$PIDS" ] && tac "$PIDS" | while read -r p; do kill "$p" 2>/dev/null; done
    rm -f "$PIDS"; echo down;;
  *) sed -n 2,9p "$0";;
esac
