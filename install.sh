#!/usr/bin/env bash
# ==============================================================================
#  Duskytunes: music player for Dusky and Arch Linux
#  Maintained by Ubaid (https://github.com/Ubaidullah-Web-Dev/Duskytunes)
#
#  Usage:
#    curl -sSL https://raw.githubusercontent.com/Ubaidullah-Web-Dev/Duskytunes/main/install.sh | bash
#    or:
#    ./install.sh
# ==============================================================================
set -euo pipefail

# Text styling
BOLD="$(tput bold 2>/dev/null || true)"
GREEN="$(tput setaf 2 2>/dev/null || true)"
CYAN="$(tput setaf 6 2>/dev/null || true)"
YELLOW="$(tput setaf 3 2>/dev/null || true)"
RED="$(tput setaf 1 2>/dev/null || true)"
RESET="$(tput sgr0 2>/dev/null || true)"

log_info()  { printf "${CYAN}==>${RESET} ${BOLD}%s${RESET}\n" "$1"; }
log_ok()    { printf "${GREEN}  ✓${RESET} %s\n" "$1"; }
log_warn()  { printf "${YELLOW}  !${RESET} %s\n" "$1"; }
log_err()   { printf "${RED}  ✗${RESET} %s\n" "$1" >&2; }

printf "\n"
printf "${CYAN}${BOLD}"
cat << 'EOF'
     ____             __          __                         
    / __ \__  _______/ /____  __/ /___  ______  ___  _____   
   / / / / / / / ___/ //_/ / / / __/ / / / __ \/ _ \/ ___/   
  / /_/ / /_/ (__  ) ,< / /_/ / /_/ /_/ / / / /  __(__  )    
 /_____/\__,_/____/_/|_|\__, /\__/\__,_/_/ /_/\___/____/     
                       /____/                                
EOF
printf "${RESET}"
printf "   ${BOLD}Duskytunes Installer for Dusky OS & Arch Linux${RESET}\n"
printf "   ${CYAN}Created & Maintained by Ubaid${RESET}\n\n"

# Verify system is Arch/pacman-based
if ! command -v pacman >/dev/null 2>&1; then
  log_err "This installer requires an Arch-based Linux distribution (with pacman)."
  exit 1
fi

if [[ ${EUID:-$(id -u)} -eq 0 ]]; then
  log_err "Please run this script as your regular user (not root). It will invoke sudo when needed."
  exit 1
fi

INSTALLER_URL="https://raw.githubusercontent.com/Ubaidullah-Web-Dev/Duskytunes/main/install.sh"

# Open a command in a terminal window: $TERMINAL, xdg-terminal-exec, then the common emulators.
open_in_terminal() {
  local cmd=$1 t
  for t in "${TERMINAL:-}" xdg-terminal-exec kitty foot alacritty wezterm ghostty konsole gnome-terminal xterm; do
    [[ -n "$t" ]] && command -v "$t" >/dev/null 2>&1 || continue
    case "$t" in
      xdg-terminal-exec) setsid -f "$t" bash -c "$cmd" ;;
      kitty) setsid -f kitty --title "Duskytunes installer" bash -c "$cmd" ;;
      foot) setsid -f foot --title "Duskytunes installer" bash -c "$cmd" ;;
      wezterm) setsid -f wezterm start -- bash -c "$cmd" ;;
      gnome-terminal) setsid -f gnome-terminal --title "Duskytunes installer" -- bash -c "$cmd" ;;
      *) setsid -f "$t" -e bash -c "$cmd" ;;
    esac
    return 0
  done
  return 1
}

# All of it is read before any of it runs: a download cut short must not run by halves.
main() {
# Started without a terminal (the in-app Update button runs `curl | bash` in the background):
# sudo has nowhere to ask for the password. Unless sudo needs none, reopen in a terminal window.
if [[ ! -t 1 && -z "${DUSKYTUNES_INSTALLER_TERMINAL:-}" ]] && ! sudo -n true 2>/dev/null; then
  if [[ -f "${BASH_SOURCE[0]:-}" ]]; then
    run="DUSKYTUNES_INSTALLER_TERMINAL=1 bash $(printf '%q' "$(readlink -f "${BASH_SOURCE[0]}")")"
  else
    run="curl -fsSL $(printf '%q' "$INSTALLER_URL") | DUSKYTUNES_INSTALLER_TERMINAL=1 bash"
  fi
  run="$run; s=\$?; echo; if [ \$s -eq 0 ]; then echo 'Done. You can close this window.'; else echo \"The installer stopped (exit \$s).\"; fi; read -r -p 'Press Enter to close. ' _"
  if open_in_terminal "$run"; then
    exit 0
  fi
  command -v notify-send >/dev/null 2>&1 \
    && notify-send -a Duskytunes "Duskytunes update" "Open a terminal and run: curl -fsSL $INSTALLER_URL | bash"
  log_err "No terminal to ask for your password in. Run: curl -fsSL $INSTALLER_URL | bash"
  exit 1
fi

# Step 1: Install system dependencies. duskytunesd links libmpv, duskytunes-web WebKitGTK 4.1 (and
# through it GTK 3, libsoup 3, JavaScriptCore); duskytunes-ui draws with Vulkan or OpenGL on Wayland,
# listens for the visualizer with pw-record, opens file pickers with zenity and links with
# xdg-open; the type is Geologica, Grenze Gotisch and Forum (built in), with Noto CJK for
# Japanese/Chinese/Korean titles.
DEPS=(
  wayland libxkbcommon vulkan-icd-loader libglvnd pipewire-audio webkit2gtk-4.1 libappindicator mpv yt-dlp ffmpeg openssl librsvg
  desktop-file-utils hicolor-icon-theme xdg-utils zenity polkit
  noto-fonts-cjk git curl
)

# Arch only supports adding packages to an up-to-date system. If the package database is newer
# than what is installed (some tool ran `pacman -Sy`), `pacman -S` of even one package can pull a
# library newer than the rest of the system was built against: an ffmpeg that needs an x265 the
# system does not have breaks ffmpeg, mpv and Duskytunes' daemon. So: nothing missing, no pacman
# at all; something missing, a full `pacman -Syu` that installs it with everything in step.
full_upgrade() {
  log_info "Running a full system upgrade (sudo pacman -Syu), the safe way to add packages on Arch..."
  sudo pacman -Syu --needed --noconfirm "$@"
}
mapfile -t MISSING < <(pacman -T "${DEPS[@]}" 2>/dev/null || true)
if ((${#MISSING[@]} == 0)); then
  log_ok "All runtime dependencies are already installed."
else
  log_info "Missing dependencies: ${MISSING[*]}"
  full_upgrade "${MISSING[@]}"
  log_ok "All runtime dependencies installed."
fi

# Locate or fetch source tree
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]:-$0}")" 2>/dev/null && pwd || true)"
TEMP_DIR=""
IPADIC_TMP=""
trap 'rm -rf "$TEMP_DIR" "$IPADIC_TMP"' EXIT

if [[ -f "$SCRIPT_DIR/packaging/linux/duskytunes.desktop" && -d "$SCRIPT_DIR/bin/x86_64" ]]; then
  SRC_ROOT="$SCRIPT_DIR"
else
  log_info "Downloading Duskytunes source files..."
  TEMP_DIR="$(mktemp -d /tmp/duskytunes-install-XXXXXX)"
  git clone --depth 1 https://github.com/Ubaidullah-Web-Dev/Duskytunes.git "$TEMP_DIR"
  SRC_ROOT="$TEMP_DIR"
fi

# Step 2: Check it before anything on this system is replaced. Up to v3.0.0 the old version was removed
# first, so a failed upgrade or download left no Duskytunes at all.
BIN_DIR="$SRC_ROOT/bin/x86_64"
for b in duskytunes duskytunesd duskytunes-web duskytunes-ui duskytunes-cli; do
  if [[ ! -s "$BIN_DIR/$b" ]]; then
    log_err "$b is missing from the download. Nothing was changed; run this installer again."
    exit 1
  fi
done

# The daemon must load every library it links (libmpv -> ffmpeg -> codecs, WebKitGTK). A system
# left half-upgraded (a library newer than its dependencies) fails here with "cannot open shared
# object file"; the only safe repair on Arch is a full upgrade.
missing_libs() { ldd "$BIN_DIR/duskytunesd" "$BIN_DIR/duskytunes-web" 2>/dev/null | awk '/not found/{print $1}' | sort -u | tr '\n' ' '; }
BROKEN="$(missing_libs)"
if [[ -n "$BROKEN" ]]; then
  log_warn "System libraries are out of step (a partial upgrade); missing: $BROKEN"
  full_upgrade
  BROKEN="$(missing_libs)"
  if [[ -n "$BROKEN" ]]; then
    log_err "duskytunesd cannot load: $BROKEN. Nothing was changed. Run 'sudo pacman -Syu', then this installer again."
    exit 1
  fi
  log_ok "System libraries repaired."
fi

# Japanese lyrics-romanization dictionary: mecab-ipadic 2.7.0 compiled for vibrato (~7.7 MiB),
# the same pinned, checksummed archive packaging/arch/PKGBUILD ships. duskytunesd reads it from
# /usr/share/duskytunes/dict/ipadic/ (crates/core/src/romanize/japanese.rs) only while it romanizes
# a Japanese song. It is optional: without it Japanese lyrics just show no romaji line.
log_info "Downloading the Japanese lyrics-romanization dictionary..."
IPADIC_URL="https://github.com/daac-tools/vibrato/releases/download/v0.5.0/ipadic-mecab-2_7_0.tar.xz"
IPADIC_SHA256="4764f983b7c3a9e1cb6a5ee945e00558efd812980e0dad61224f63ee3b0475d9"
IPADIC_TMP="$(mktemp -d /tmp/duskytunes-ipadic-XXXXXX)"
HAVE_IPADIC=0
if curl -fsSL "$IPADIC_URL" -o "$IPADIC_TMP/ipadic.tar.xz" \
  && echo "$IPADIC_SHA256  $IPADIC_TMP/ipadic.tar.xz" | sha256sum -c --quiet - \
  && tar -C "$IPADIC_TMP" -xJf "$IPADIC_TMP/ipadic.tar.xz"; then
  HAVE_IPADIC=1
else
  log_warn "Could not fetch the Japanese dictionary; Japanese lyrics will show without romaji."
fi

if ! sudo true; then
  log_err "Installing needs your password. Nothing was changed."
  exit 1
fi

# An open window is reopened at the end. Up to v2.1 it was a Quickshell process.
OLD_CLIENT='qs -p /usr/share/duskytunes/client'
WAS_RUNNING=0
if pgrep -x duskytunes-ui >/dev/null 2>&1 || pgrep -f "$OLD_CLIENT" >/dev/null 2>&1; then WAS_RUNNING=1; fi

# Step 3: Put the new version in place, in one go. If it stops half way, say how to finish.
trap 'log_err "The installation stopped half way. Run this installer again to finish it: curl -fsSL $INSTALLER_URL | bash"' ERR

# A copy installed as a pacman package gives way to this one: its files would be in the way of the next.
if pacman -Q duskytunes >/dev/null 2>&1; then
  log_info "Replacing the duskytunes package..."
  sudo pacman -Rdd --noconfirm duskytunes
fi

log_info "Installing Duskytunes..."
sudo install -Dm755 "$BIN_DIR/duskytunes" "/usr/bin/duskytunes"
sudo install -Dm755 "$BIN_DIR/duskytunesd" "/usr/bin/duskytunesd"
# The browser engine by itself: started only for a sign-in or a scrambled address.
sudo install -Dm755 "$BIN_DIR/duskytunes-web" "/usr/bin/duskytunes-web"
sudo install -Dm755 "$BIN_DIR/duskytunes-ui" "/usr/bin/duskytunes-ui"
sudo install -Dm755 "$BIN_DIR/duskytunes-cli" "/usr/bin/duskytunes-cli"
if [[ -f "$BIN_DIR/duskytunes-sync" ]]; then
  sudo install -Dm755 "$BIN_DIR/duskytunes-sync" "/usr/bin/duskytunes-sync"
fi

# The window's name up to v2.1, for key binds that still use it.
sudo rm -f "/usr/bin/duskytunes-qml"
sudo ln -s duskytunes-ui "/usr/bin/duskytunes-qml"
sudo install -Dm755 "$SRC_ROOT/scripts/diagnostics.sh" "/usr/bin/duskytunes-diagnostics"
log_ok "Binaries installed to /usr/bin."

# The menu entry goes in with the program, before the parts that only make it nicer.
log_info "Installing desktop entry and icons..."
sudo install -Dm644 "$SRC_ROOT/packaging/linux/duskytunes.desktop" "/usr/share/applications/duskytunes.desktop"
mkdir -p "$HOME/.local/share/applications"
install -Dm644 "$SRC_ROOT/packaging/linux/duskytunes.desktop" "$HOME/.local/share/applications/duskytunes.desktop"
sudo rm -f "/usr/share/applications/ryotunes.desktop"
rm -f "$HOME/.local/share/applications/ryotunes.desktop"

for s in 32x32 64x64 128x128 256x256 512x512; do
  sudo install -Dm644 "$SRC_ROOT/packaging/icons/$s.png" "/usr/share/icons/hicolor/$s/apps/duskytunes.png"
done
sudo install -Dm644 "$SRC_ROOT/packaging/icons/duskytunes.svg" "/usr/share/icons/hicolor/scalable/apps/duskytunes.svg"

sudo gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor 2>/dev/null || true
sudo update-desktop-database -q /usr/share/applications 2>/dev/null || true
update-desktop-database -q "$HOME/.local/share/applications" 2>/dev/null || true
log_ok "Desktop entry and icons registered."

# Skins, and clear out what versions up to 2.1 left behind: their interface ran on Quickshell and
# kept its Dusky.Ui module in three places outside /usr/share/duskytunes.
log_info "Installing skins..."
for old in "$HOME/.local/lib/qt6/qml/Dusky" "$HOME/.local/share/quickshell/Dusky"; do
  if [[ -f "$old/Ui/Singletons/Tokens.qml" ]]; then
    rm -rf "$old/Ui"
    rmdir "$old" 2>/dev/null || true
  fi
done
if [[ -f /usr/lib/qt6/qml/Dusky/Ui/Singletons/Tokens.qml ]] && ! pacman -Qo /usr/lib/qt6/qml/Dusky/Ui >/dev/null 2>&1; then
  sudo rm -rf /usr/lib/qt6/qml/Dusky/Ui
  sudo rmdir /usr/lib/qt6/qml/Dusky 2>/dev/null || true
fi
sudo rm -rf "/usr/share/duskytunes"
sudo install -dm755 "/usr/share/duskytunes"
# The version on disk: Settings compares it with the running one after an update.
VERSION="$(sed -n 's/^version = "\([0-9.]*\)"/\1/p' "$SRC_ROOT/Cargo.toml" | head -1)"
printf '%s\n' "$VERSION" | sudo tee "/usr/share/duskytunes/version" >/dev/null
sudo install -dm755 "/usr/share/duskytunes/skins"
sudo cp -R "$SRC_ROOT/skins/." "/usr/share/duskytunes/skins/"
sudo install -Dm644 "$SRC_ROOT/matugen/duskytunes.json" "/usr/share/duskytunes/matugen/duskytunes.json"
for face in Geologica GrenzeGotisch Forum; do
  sudo install -Dm644 "$SRC_ROOT/fonts/$face-OFL.txt" "/usr/share/licenses/duskytunes/$face-OFL.txt"
done
sudo install -Dm644 "$SRC_ROOT/fonts/faces/OFL.txt" "/usr/share/licenses/duskytunes/faces-OFL.txt"
sudo install -Dm644 "$SRC_ROOT/fonts/faces/SpecialElite-Apache-2.0.txt" "/usr/share/licenses/duskytunes/SpecialElite-Apache-2.0.txt"

if ((HAVE_IPADIC)); then
  sudo install -Dm644 "$IPADIC_TMP/ipadic-mecab-2_7_0/system.dic.zst" "/usr/share/duskytunes/dict/ipadic/system.dic.zst"
  # IPADIC keeps NAIST's own license, not the GPL: its notices travel with it.
  sudo install -Dm644 "$IPADIC_TMP/ipadic-mecab-2_7_0/COPYING" "/usr/share/licenses/duskytunes/IPADIC-COPYING"
  sudo install -Dm644 "$IPADIC_TMP/ipadic-mecab-2_7_0/NOTICE" "/usr/share/licenses/duskytunes/IPADIC-NOTICE"
  log_ok "Japanese dictionary installed to /usr/share/duskytunes/dict/ipadic."
fi
log_ok "Skins installed to /usr/share/duskytunes."

# Step 4: Configure Matugen Dynamic Theming for Dusky / Arch Users
log_info "Configuring Matugen dynamic theming..."
MATUGEN_DIR="$HOME/.config/matugen"
MATUGEN_CONF="$MATUGEN_DIR/config.toml"
DUSKYTUNES_SKINS="$HOME/.config/duskytunes/skins/matugen"
mkdir -p "$DUSKYTUNES_SKINS"

if command -v matugen >/dev/null 2>&1; then
  mkdir -p "$MATUGEN_DIR/templates"
  install -Dm644 "$SRC_ROOT/matugen/duskytunes.json" "$MATUGEN_DIR/templates/duskytunes.json"

  if [[ -f "$MATUGEN_CONF" ]]; then
    if ! grep -q "templates.duskytunes" "$MATUGEN_CONF"; then
      cat << 'MATUGEN_EOF' >> "$MATUGEN_CONF"

[templates.duskytunes]
input_path  = '/usr/share/duskytunes/matugen/duskytunes.json'
output_path = '~/.config/duskytunes/skins/matugen/skin.json'
MATUGEN_EOF
      log_ok "Registered Duskytunes template in ~/.config/matugen/config.toml"
    fi
  else
    mkdir -p "$MATUGEN_DIR"
    cat << 'MATUGEN_EOF' > "$MATUGEN_CONF"
[config]

[templates.duskytunes]
input_path  = '/usr/share/duskytunes/matugen/duskytunes.json'
output_path = '~/.config/duskytunes/skins/matugen/skin.json'
MATUGEN_EOF
    log_ok "Created ~/.config/matugen/config.toml with Duskytunes template"
  fi

  # First skin from the current wallpaper, so a fresh install is themed before the next wallpaper
  # change. Only the Duskytunes template runs (a one-template config): the rest of the user's
  # matugen setup and its hooks (GTK, Qt, terminals...) are left exactly as they are.
  WALLPAPER=""
  for f in \
    "$HOME/.config/dusky/settings/dusky_theme/current_image" \
    "$HOME/.config/dusky/settings/dusky_theme/dark_wal" \
    "$HOME/.config/dusky/settings/dusky_theme/current_fav"; do
    [[ -r "$f" ]] || continue
    line="$(head -n1 "$f" 2>/dev/null)"
    for w in "$line" "${line%% *}"; do
      if [[ -n "$w" && -f "$w" ]]; then WALLPAPER="$w"; break 2; fi
    done
  done
  if [[ -z "$WALLPAPER" ]]; then
    for w in "$HOME/Pictures/Wallpapers"/* "$HOME/Pictures/wallpapers"/* "$HOME/Pictures"/*.{png,jpg,jpeg}; do
      if [[ -f "$w" ]]; then WALLPAPER="$w"; break; fi
    done
  fi

  if [[ -n "$WALLPAPER" ]]; then
    log_info "Generating the Matugen skin from $WALLPAPER..."
    ONE_TEMPLATE="$(mktemp /tmp/duskytunes-matugen-XXXXXX.toml)"
    cat > "$ONE_TEMPLATE" << MATUGEN_EOF
[config]

[templates.duskytunes]
input_path  = '/usr/share/duskytunes/matugen/duskytunes.json'
output_path = '$DUSKYTUNES_SKINS/skin.json'
MATUGEN_EOF
    matugen -c "$ONE_TEMPLATE" --source-color-index 0 image "$WALLPAPER" >/dev/null 2>&1 || \
      matugen -c "$ONE_TEMPLATE" --prefer saturation image "$WALLPAPER" >/dev/null 2>&1 || true
    rm -f "$ONE_TEMPLATE"
    if [[ -f "$DUSKYTUNES_SKINS/skin.json" ]]; then
      log_ok "Generated ~/.config/duskytunes/skins/matugen/skin.json"
    fi
  fi
fi

# On Dusky the Matugen and System skins also follow ~/.config/matugen/generated/dusky.json, which
# Dusky's own matugen config rewrites on every wallpaper change: Duskytunes stays in step with the
# wallpaper even if a Dusky update rewrites config.toml without the block above.
if [[ -f "$HOME/.config/matugen/generated/dusky.json" ]]; then
  log_ok "Following Dusky's live wallpaper palette (~/.config/matugen/generated/dusky.json)."
fi

# Step 5: Configure and Start Systemd User Service
log_info "Configuring background daemon socket..."
mkdir -p "$HOME/.config/systemd/user"
cp -f "$SRC_ROOT/packaging/linux/duskytunesd.socket" "$HOME/.config/systemd/user/"
cp -f "$SRC_ROOT/packaging/linux/duskytunesd.service" "$HOME/.config/systemd/user/"

sudo install -Dm644 "$SRC_ROOT/packaging/linux/duskytunesd.socket" "/usr/lib/systemd/user/duskytunesd.socket"
sudo install -Dm644 "$SRC_ROOT/packaging/linux/duskytunesd.service" "/usr/lib/systemd/user/duskytunesd.service"
sudo install -Dm644 "$SRC_ROOT/packaging/linux/90-duskytunes.preset" "/usr/lib/systemd/user-preset/90-duskytunes.preset"

sudo rm -f "/usr/lib/systemd/user/ryotunesd.socket" "/usr/lib/systemd/user/ryotunesd.service" "/usr/lib/systemd/user-preset/90-ryotunes.preset"
rm -f "$HOME/.config/systemd/user/ryotunesd.socket" "$HOME/.config/systemd/user/ryotunesd.service"

# A Duskytunes that is already open is still the old build: stop it and its daemon
# (gracefully first; a daemon started outside systemd is not stopped by the unit), and reopen it
# on the new build at the end.
if pgrep -x duskytunesd >/dev/null 2>&1; then
  timeout 5 duskytunes-cli quit >/dev/null 2>&1 || true
fi

systemctl --user daemon-reload 2>/dev/null || true
systemctl --user stop ryotunesd.socket ryotunesd.service 2>/dev/null || true
systemctl --user disable ryotunesd.socket ryotunesd.service 2>/dev/null || true
systemctl --user stop duskytunesd.socket duskytunesd.service 2>/dev/null || true
pkill -x duskytunesd 2>/dev/null || true
pkill -x duskytunes-ui 2>/dev/null || true
pkill -f "$OLD_CLIENT" 2>/dev/null || true
systemctl --user enable --now duskytunesd.socket 2>/dev/null || true

# Runtime socket directory
USER_RUNTIME="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
if [[ -d "$USER_RUNTIME" ]]; then
  mkdir -p "$USER_RUNTIME/duskytunes"
  rm -rf "$USER_RUNTIME/ryotunes"
fi
log_ok "Background daemon socket active."

printf "\n"
printf "${GREEN}${BOLD}======================================================${RESET}\n"
printf "${GREEN}${BOLD}  Duskytunes has been successfully installed!${RESET}\n"
printf "${GREEN}${BOLD}======================================================${RESET}\n\n"
if [[ $WAS_RUNNING -eq 1 ]]; then
  log_info "Reopening Duskytunes on the new version..."
  setsid -f duskytunes >/dev/null 2>&1 || true
fi
printf "Installed version: ${BOLD}%s${RESET}\n" "$VERSION"
printf "Launch it by running:  ${CYAN}${BOLD}duskytunes${RESET}\n"
printf "Or search for ${BOLD}Duskytunes${RESET} in your application menu (Rofi).\n\n"
}

main "$@"
