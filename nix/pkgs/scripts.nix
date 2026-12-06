# Small shell tools that glue ThinBook together.
{
  lib,
  writeShellApplication,
  symlinkJoin,
  coreutils,
  gnugrep,
  gnused,
  util-linux,
  procps,
  sway,
  swayidle,
  swaylock,
  foot,
  systemd,
  gptfdisk,
  cryptsetup,
  dosfstools,
  e2fsprogs,
  nixos-install-tools,
  git,
  nix,
  networkmanager,
  gawk,
  nixos-rebuild,
}:

let
  setting = ''
    # setting KEY DEFAULT — read a value from the launcher's settings.toml
    setting() {
      local f="''${HOME:-/home/thin}/.config/thinbook/settings.toml"
      local v=""
      [ -r "$f" ] && v=$(grep -E "^$1 *=" "$f" | head -1 | sed -E 's/^[^=]*= *//; s/^"//; s/"$//')
      echo "''${v:-$2}"
    }
  '';

  session = writeShellApplication {
    name = "thinbook-session";
    runtimeInputs = [ sway ];
    text = ''
      export XDG_CURRENT_DESKTOP=sway
      export XDG_SESSION_TYPE=wayland
      export MOZ_ENABLE_WAYLAND=1
      export QT_QPA_PLATFORM="wayland;xcb"
      export SDL_VIDEODRIVER=wayland
      exec sway -c /etc/thinbook/sway.conf
    '';
  };

  launcherLoop = writeShellApplication {
    name = "thinbook-launcher-loop";
    runtimeInputs = [ coreutils ];
    text = ''
      # Keep the launcher running; if it ever crashes, bring it back.
      while true; do
        thinbook-launcher || true
        sleep 1
      done
    '';
  };

  terminal = writeShellApplication {
    name = "thinbook-terminal";
    runtimeInputs = [ sway foot ];
    text = ''
      swaymsg -q workspace number 2
      exec foot --app-id=thinbook-terminal --title=Terminal "$@"
    '';
  };

  welcome = writeShellApplication {
    name = "thinbook-welcome";
    runtimeInputs = [ coreutils ];
    text = ''
      b=$'\e[1m'; d=$'\e[2m'; c=$'\e[38;5;75m'; r=$'\e[0m'
      cat <<MSG

        ''${c}''${b}ThinBook terminal''${r}

        ''${b}claude''${r}          Claude Code — describe a problem, it investigates and fixes it
        ''${b}cursor-agent''${r}    Cursor's coding agent
        ''${b}nmcli''${r}           Wi-Fi and network       ''${b}bluetoothctl''${r}  Bluetooth
        ''${b}vainfo''${r}          check video hardware    ''${b}htop''${r}          what's running

        ''${d}Ctrl+Alt+Esc goes back to your workspaces. Type exit to close.''${r}

      MSG
    '';
  };

  lock = writeShellApplication {
    name = "thinbook-lock";
    runtimeInputs = [ swaylock ];
    text = ''
      [ -e /etc/thinbook-live ] && exit 0
      exec swaylock -f --color 1d1d20 --indicator-radius 80 \
        --inside-color 2a2a2eff --ring-color 3584e4ff --key-hl-color 62a0eaff \
        --line-color 00000000 --separator-color 00000000 --text-color deddda \
        --inside-ver-color 3584e4ff --ring-ver-color 62a0eaff
    '';
  };

  idle = writeShellApplication {
    name = "thinbook-idle";
    runtimeInputs = [ swayidle procps coreutils gnugrep gnused ];
    text = setting + ''
      if [ "''${1:-}" = "--restart" ]; then
        pkill -x swayidle || true
        sleep 0.2
        setsid thinbook-idle >/dev/null 2>&1 < /dev/null &
        exit 0
      fi
      mins=$(setting lock_minutes 10)
      args=(before-sleep thinbook-lock)
      if [ "$mins" -gt 0 ] 2>/dev/null; then
        secs=$((mins * 60))
        args=(timeout $((secs - 30)) 'brightnessctl -q -s set 20%' resume 'brightnessctl -q -r'
              timeout "$secs" thinbook-lock
              timeout $((secs + 30)) 'swaymsg "output * power off"' resume 'swaymsg "output * power on"'
              "''${args[@]}")
      fi
      exec swayidle -w "''${args[@]}"
    '';
  };

  lid = writeShellApplication {
    name = "thinbook-lid";
    runtimeInputs = [ systemd coreutils gnugrep gnused ];
    text = setting + ''
      case "$(setting lid_action poweroff)" in
        suspend) systemctl suspend ;;
        hibernate) systemctl hibernate || systemctl suspend ;;
        nothing) ;;
        *) systemctl poweroff ;;
      esac
    '';
  };

  update = writeShellApplication {
    name = "thinbook-update";
    runtimeInputs = [ git nix nixos-rebuild coreutils ];
    text = ''
      if [ "$(id -u)" -ne 0 ]; then exec sudo "$0" "$@"; fi
      src=/etc/thinbook/src
      read -r remote branch < /etc/thinbook/update-source
      echo "Checking for a newer ThinBook…"
      if [ ! -d "$src/.git" ]; then
        tmp=$(mktemp -d)
        git clone --depth 1 --branch "$branch" "$remote" "$tmp/src" || {
          echo
          echo "Couldn't download the ThinBook source from $remote."
          echo "If the GitHub repository is private, make it public or run: gh auth login"
          exit 1
        }
        rm -rf "$src"
        mkdir -p "$(dirname "$src")"
        mv "$tmp/src" "$src"
      else
        git -C "$src" pull --ff-only
      fi
      echo
      echo "Building and switching (the T2 kernel comes pre-built from the t2linux cache)…"
      nixos-rebuild switch --flake "$src#thinbook"
      echo
      echo "Up to date. The previous version is still in the boot menu (hold Space at startup)."
    '';
  };

  factoryReset = writeShellApplication {
    name = "thinbook-factory-reset";
    runtimeInputs = [ coreutils systemd networkmanager ];
    text = ''
      if [ "$(id -u)" -ne 0 ]; then exec sudo "$0" "$@"; fi
      echo "Removing workspaces, saved passwords, Wi-Fi networks and Bluetooth pairings…"
      rm -rf /home/thin/.config/thinbook /home/thin/.local/share/thinbook \
             /home/thin/.config/freerdp /home/thin/.config/rustdesk \
             /home/thin/.config/Moonlight\ Game\ Streaming\ Project /home/thin/.vnc
      rm -f /etc/NetworkManager/system-connections/*
      rm -rf /var/lib/bluetooth/*
      echo "Done. Restarting…"
      sleep 2
      systemctl reboot
    '';
  };

  install = writeShellApplication {
    name = "thinbook-install";
    runtimeInputs = [
      coreutils
      util-linux
      gptfdisk
      cryptsetup
      dosfstools
      e2fsprogs
      nixos-install-tools
      systemd
      gnugrep
      gawk
      git
    ];
    text = builtins.readFile ./thinbook-install.sh;
  };
in
symlinkJoin {
  name = "thinbook-scripts";
  paths = [
    session
    launcherLoop
    terminal
    welcome
    lock
    idle
    lid
    update
    factoryReset
    install
  ];
  meta.platforms = lib.platforms.linux;
}
