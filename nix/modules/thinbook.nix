# Everything shared by the installed system and the live USB image.
# Rule of thumb: every package and service here has a reason (see docs/feasibility-assessment.md §8).
{
  config,
  lib,
  pkgs,
  nixos-hardware,
  ...
}:

let
  swayConfig = pkgs.callPackage ../pkgs/sway-config.nix { };
in
{
  imports = [ nixos-hardware.nixosModules.apple-t2 ];

  system.stateVersion = "26.11";
  nixpkgs.hostPlatform = "x86_64-linux";
  # Unfree: Apple Wi-Fi/Bluetooth firmware, Claude Code, Cursor Agent.
  nixpkgs.config.allowUnfree = true;

  # ------------------------------------------------------------------ T2 hardware
  # t2linux kernel (keyboard/trackpad/audio/camera drivers) comes from the imported module.
  # Wi-Fi/Bluetooth firmware, pulled from Apple's macOS Sonoma recovery image at build time.
  # Same as hardware.apple-t2.firmware.enable, but with a fix: upstream's wifi script uses
  # str.lstrip(path) to cut a path prefix, which strips *characters*, so the build fails
  # at random depending on the letters in its temp folder name.
  hardware.firmware = [
    (pkgs.callPackage "${nixos-hardware}/apple/t2/pkgs/brcm-firmware" {
      version = "sonoma";
      callPackage =
        f: args:
        if baseNameOf (toString f) == "get-firmware.nix" then
          (pkgs.callPackage f args).overrideAttrs (old: {
            postPatch = (old.postPatch or "") + ''
              substituteInPlace asahi_firmware/wifi.py \
                --replace-fail 'subpath = dirpath.lstrip(source_path)' \
                               'subpath = dirpath[len(source_path):].lstrip("/")'
            '';
          })
        else
          pkgs.callPackage f args;
    })
    # Only the GPU firmware this Mac needs, not the whole 1 GB+ linux-firmware.
    (pkgs.runCommand "thinbook-intel-gpu-firmware" { } ''
      mkdir -p $out/lib/firmware
      cp -r ${pkgs.linux-firmware}/lib/firmware/i915 $out/lib/firmware/
    '')
  ];
  hardware.enableRedistributableFirmware = lib.mkDefault false;
  hardware.wirelessRegulatoryDatabase = true;

  boot.kernelParams = [
    "quiet"
    "loglevel=3"
    "udev.log_level=3"
    # Intel GPU power saving (panel self refresh + framebuffer compression).
    "i915.enable_psr=1"
    "i915.enable_fbc=1"
  ];
  boot.consoleLogLevel = 3;
  boot.initrd.verbose = false;
  boot.kernel.sysctl."vm.swappiness" = 10;

  # Hide the T2's internal USB-Ethernet link from the network list.
  services.udev.extraRules = ''
    SUBSYSTEM=="net", ACTION=="add", ATTR{address}=="ac:de:48:00:11:22", NAME="t2_ncm"
  '';

  # Hardware video decoding (H.264 / HEVC / VP9) for the remote desktop clients.
  hardware.graphics = {
    enable = true;
    extraPackages = [ pkgs.intel-media-driver ];
  };
  environment.sessionVariables.LIBVA_DRIVER_NAME = "iHD";

  # ------------------------------------------------------------------ lean base system
  documentation.enable = false;
  documentation.man.enable = false;
  environment.defaultPackages = [ ];
  programs.command-not-found.enable = false;
  programs.nano.enable = false;
  services.journald.extraConfig = ''
    Storage=volatile
    RuntimeMaxUse=32M
  '';
  zramSwap = {
    enable = true;
    memoryPercent = 25;
  };
  fonts = {
    enableDefaultPackages = false;
    packages = [
      pkgs.adwaita-fonts
      pkgs.noto-fonts-color-emoji
    ];
    fontconfig.defaultFonts = {
      sansSerif = [ "Adwaita Sans" ];
      monospace = [ "Adwaita Mono" ];
      emoji = [ "Noto Color Emoji" ];
    };
  };

  # ------------------------------------------------------------------ networking
  networking.hostName = "thinbook";
  networking.networkmanager = {
    enable = true;
    wifi.backend = "iwd"; # avoids the wpa_supplicant 2.11 Broadcom regression
    wifi.powersave = true;
    plugins = lib.mkForce [ ]; # WireGuard is built in; no OpenVPN/vpnc/etc. bloat
    unmanaged = [ "interface-name:t2_ncm" ];
  };
  services.resolved.enable = true;
  networking.nftables.enable = true;
  networking.firewall = {
    enable = true;
    allowedTCPPorts = [ ];
    allowedUDPPorts = [ ];
  };
  # Moonlight needs to receive its stream; it's outbound-initiated so conntrack covers it.

  # ------------------------------------------------------------------ audio & bluetooth
  security.rtkit.enable = true;
  services.pipewire = {
    enable = true;
    alsa.enable = true;
    pulse.enable = true; # FreeRDP's sound/microphone channels use the pulse API
    wireplumber.enable = true;
  };
  # Bluetooth: AirPods, headphones, mice, keyboards.
  hardware.bluetooth = {
    enable = true;
    powerOnBoot = true; # so AirPods and mice reconnect by themselves (turn off in Settings to save battery)
    settings = {
      General = {
        # Dual mode: classic audio (AirPods, headphones) + Bluetooth LE (mice, keyboards).
        ControllerMode = "dual";
        FastConnectable = true; # quicker AirPods reconnects
        JustWorksRepairing = "always"; # re-pairing AirPods after they were paired to an iPhone
        Experimental = true; # reports device battery levels (shown in Settings)
        KernelExperimental = true;
      };
      Policy.AutoEnable = true;
    };
  };
  # High-quality Bluetooth audio: AAC (what AirPods use), SBC-XQ, mSBC for clear calls,
  # and automatic switch to the headset mic when an app (e.g. an RDP call) needs it.
  services.pipewire.wireplumber.extraConfig."51-thinbook-bluetooth" = {
    "monitor.bluez.properties" = {
      "bluez5.enable-sbc-xq" = true;
      "bluez5.enable-msbc" = true;
      "bluez5.enable-hw-volume" = true;
      "bluez5.codecs" = [
        "aac"
        "sbc_xq"
        "sbc"
        "msbc"
        "cvsd"
        "lc3"
        "opus_05"
      ];
      "bluez5.roles" = [
        "a2dp_sink"
        "a2dp_source"
        "bap_sink"
        "bap_source"
        "hfp_hf"
        "hfp_ag"
        "hsp_hs"
        "hsp_ag"
      ];
    };
    "wireplumber.settings" = {
      "bluetooth.autoswitch-to-headset-profile" = true;
    };
  };
  # Pairing agent that accepts "just works" pairing (AirPods, headphones, mice) without a pop-up.
  systemd.user.services.thinbook-bt-agent = {
    description = "Bluetooth pairing agent";
    wantedBy = [ "default.target" ];
    after = [ "dbus.service" ];
    serviceConfig = {
      ExecStart = "${pkgs.bluez-tools}/bin/bt-agent --capability=NoInputNoOutput";
      Restart = "on-failure";
      RestartSec = 5;
    };
  };

  # ------------------------------------------------------------------ power
  # Lid handling is done by sway (thinbook-lid) so it follows the choice in Settings.
  services.logind.settings.Login = {
    HandleLidSwitch = "ignore";
    HandleLidSwitchExternalPower = "ignore";
    HandleLidSwitchDocked = "ignore";
    HandlePowerKey = "poweroff";
  };

  # ------------------------------------------------------------------ user & session
  users.mutableUsers = true;
  users.users.thin = {
    isNormalUser = true;
    uid = 1000;
    description = "ThinBook";
    extraGroups = [
      "wheel"
      "networkmanager"
      "video"
      "audio"
      "input"
    ];
  };
  # The disk passphrase at boot is the real lock; after that, go straight to the launcher.
  services.getty.autologinUser = "thin";
  environment.loginShellInit = ''
    if [ "$(tty)" = /dev/tty1 ] && [ -z "$WAYLAND_DISPLAY" ] && [ "$USER" = thin ]; then
      exec thinbook-session
    fi
  '';
  environment.interactiveShellInit = ''
    if [ -n "$THINBOOK_TERMINAL" ] && [ -z "$THINBOOK_WELCOMED" ]; then
      export THINBOOK_WELCOMED=1
      thinbook-welcome
    fi
  '';

  security.sudo = {
    wheelNeedsPassword = true;
    extraRules = [
      {
        groups = [ "wheel" ];
        commands =
          map
            (c: {
              command = "/run/current-system/sw/bin/${c}";
              options = [ "NOPASSWD" ];
            })
            [
              "thinbook-update"
              "thinbook-factory-reset"
              "thinbook-install"
            ];
      }
    ];
  };

  programs.sway = {
    enable = true;
    wrapperFeatures.gtk = true;
    xwayland.enable = true; # started lazily, only used by the VNC client
    extraPackages = with pkgs; [
      swaylock
      swayidle
      foot
    ];
  };
  environment.etc."thinbook/sway.conf".source = swayConfig;
  environment.etc."thinbook-version".text = "ThinBook 0.1 (NixOS ${config.system.nixos.release})";
  environment.etc."xdg/foot/foot.ini".source = ../pkgs/foot.ini;

  environment.sessionVariables = {
    # Claude Code is updated with the system, not by itself.
    DISABLE_AUTOUPDATER = "1";
    GTK_THEME = "Adwaita";
  };

  environment.systemPackages = with pkgs; [
    # ThinBook itself
    thinbook-launcher
    thinbook-scripts
    adwaita-icon-theme
    # Remote desktop engines (each only runs while you're connected)
    freerdp # RDP: Windows, Linux (xrdp / GNOME Remote Desktop)
    moonlight-qt # Sunshine/GameStream hosts with a GPU
    rustdesk-flutter # Macs and machines behind NAT
    tigervnc # VNC: macOS Screen Sharing, Linux
    openssh
    tmux
    # Terminal helpers (only run when you open them)
    claude-code
    cursor-cli
    git
    htop
    libva-utils # vainfo: check hardware video decoding
    # System tools the launcher drives
    brightnessctl
    wireguard-tools
    pciutils
    usbutils
    bluez-tools
  ];

  # ------------------------------------------------------------------ nix & updates
  nix.settings = {
    experimental-features = [
      "nix-command"
      "flakes"
    ];
    substituters = [
      "https://cache.nixos.org"
      "https://t2linux.cachix.org"
      "https://cache.soopy.moe"
    ];
    trusted-public-keys = [
      "cache.nixos.org-1:6NCHdD59X431o0gWypbMrAURkbJ16ZPMQFGspcDShjY="
      "t2linux.cachix.org-1:P733c5Gt1qTcxsm+Bae0renWnT8OLs0u9+yfaK2Bejw="
      "cache.soopy.moe-1:0RZVsQeR+GOh0VQI9rvnHz55nVXkFardDqfm4+afjPo="
    ];
    auto-optimise-store = true;
  };
  nix.gc = {
    automatic = true;
    dates = "weekly";
    options = "--delete-older-than 21d";
  };
}
