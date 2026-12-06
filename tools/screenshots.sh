#!/usr/bin/env bash
# Render the launcher in a headless sway at the MacBook Air's real resolution
# (2560x1600 @ 2x) with demo data, and save PNGs to docs/screenshots/.
set -euo pipefail
cd "$(dirname "$0")/.."
out=docs/screenshots
mkdir -p "$out"

launcher=$(nix build .#launcher --no-link --print-out-paths 2>/dev/null)
tools=$(nix build --no-link --print-out-paths --impure --expr '
  let f = builtins.getFlake (toString ./.); p = f.inputs.nixpkgs.legacyPackages.x86_64-linux; in
  p.symlinkJoin { name = "shot-env"; paths = [ p.sway p.grim p.foot p.adwaita-icon-theme p.hicolor-icon-theme p.coreutils ]; }' 2>/dev/null)
fonts=$(nix build --no-link --print-out-paths --impure --expr '
  let f = builtins.getFlake (toString ./.); p = f.inputs.nixpkgs.legacyPackages.x86_64-linux; in
  p.makeFontsConf { fontDirectories = [ p.adwaita-fonts p.noto-fonts-color-emoji ]; }' 2>/dev/null)
scripts=$(nix build .#scripts --no-link --print-out-paths 2>/dev/null)

export PATH="$tools/bin:$launcher/bin:$scripts/bin:$PATH"
export XDG_DATA_DIRS="$tools/share:${XDG_DATA_DIRS:-/usr/share}"
export FONTCONFIG_FILE="$fonts"
export XDG_RUNTIME_DIR=$(mktemp -d)
export WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 WLR_HEADLESS_OUTPUTS=1
export THINBOOK_DEMO=1 THINBOOK_CONFIG_DIR=$(mktemp -d)
export LANG=C.UTF-8 GSK_RENDERER=cairo GTK_A11Y=none NO_AT_BRIDGE=1

conf=$(mktemp)
cat > "$conf" <<CONF
output HEADLESS-1 resolution 2560x1600 scale 2 bg #1d1d20 solid_color
default_border none
hide_edge_borders both
seat seat0 xcursor_theme Adwaita 24
CONF

sway -c "$conf" >/dev/null 2>&1 &
swaypid=$!
for _ in $(seq 50); do ls "$XDG_RUNTIME_DIR"/wayland-* >/dev/null 2>&1 && break; sleep 0.1; done
export WAYLAND_DISPLAY=$(basename "$(ls "$XDG_RUNTIME_DIR"/wayland-? | head -1)")
export SWAYSOCK=$(ls "$XDG_RUNTIME_DIR"/sway-ipc.* | head -1)

shot() { # name, theme, palette, then env assignments
  local name=$1 theme=$2 palette=$3; shift 3
  printf 'theme = "%s"\npalette = "%s"\n' "$theme" "$palette" > "$THINBOOK_CONFIG_DIR/settings.toml"
  env "$@" thinbook-launcher >/dev/null 2>&1 &
  local pid=$!
  sleep 4
  grim -t png "$out/$name.png"
  kill $pid 2>/dev/null || true; wait $pid 2>/dev/null || true
  sleep 0.5
  echo "saved $out/$name.png"
}

shot home light color:blue
shot home-dark dark color:blue
shot home-image light image:lake
shot home-summit dark image:summit
shot home-pride light pride:pride
shot home-trans dark pride:trans
shot settings-appearance light color:purple THINBOOK_SCREEN=settings THINBOOK_PAGE=Appearance
shot settings-appearance-dark dark pride:trans THINBOOK_SCREEN=settings THINBOOK_PAGE=Appearance THINBOOK_SCROLL=1
shot edit-workspace light color:blue THINBOOK_SCREEN=editor
shot new-workspace dark color:purple THINBOOK_SCREEN=new
shot settings-network light color:blue THINBOOK_SCREEN=settings THINBOOK_PAGE=Network
shot settings-bluetooth light color:blue THINBOOK_SCREEN=settings THINBOOK_PAGE=Bluetooth
shot settings-sound light color:blue THINBOOK_SCREEN=settings THINBOOK_PAGE=Sound
shot settings-power light color:blue THINBOOK_SCREEN=settings "THINBOOK_PAGE=Battery & Power"
shot settings-system dark color:blue THINBOOK_SCREEN=settings THINBOOK_PAGE=System

# Terminal with the welcome banner.
THINBOOK_TERMINAL=1 foot --config=nix/pkgs/foot.ini -o font="Adwaita Mono:size=11" \
  sh -c 'thinbook-welcome; printf "\033[38;5;75mthin@thinbook\033[0m:~$ claude\n"; sleep 30' >/dev/null 2>&1 &
fpid=$!
sleep 3
grim -t png "$out/terminal.png"; echo "saved $out/terminal.png"
kill $fpid 2>/dev/null || true

kill $swaypid 2>/dev/null || true
