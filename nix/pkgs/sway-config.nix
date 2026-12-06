# sway, configured as a kiosk: no bars, no borders, one full-screen thing per workspace.
# Workspace 1 = launcher, 2 = terminal, 3+ = remote sessions.
{ writeText }:
writeText "thinbook-sway.conf" ''
  set $mod Mod4

  output * bg #1d1d20 solid_color
  output eDP-1 scale 2

  default_border none
  default_floating_border pixel 1
  hide_edge_borders both
  focus_follows_mouse no
  font pango:Adwaita Sans 10
  seat seat0 xcursor_theme Adwaita 24
  include /etc/sway/config.d/*

  input type:keyboard {
    xkb_layout us
    repeat_delay 300
    repeat_rate 30
  }
  input type:touchpad {
    tap enabled
    natural_scroll enabled
    dwt enabled
    click_method clickfinger
    pointer_accel 0.2
  }

  # Launcher lives on workspace 1, terminal on 2.
  assign [app_id="dev.thinbook.Launcher"] workspace number 1
  assign [app_id="thinbook-terminal"] workspace number 2
  for_window [app_id="thinbook-session"] fullscreen enable
  for_window [app_id="com.moonlight_stream.Moonlight"] fullscreen enable
  for_window [title="^FreeRDP"] fullscreen enable
  for_window [class="Vncviewer"] fullscreen enable

  # --inhibited: works even while a remote desktop has grabbed the keyboard.
  bindsym --inhibited Ctrl+Alt+Escape workspace number 1
  bindsym --inhibited Ctrl+Alt+t exec thinbook-terminal
  bindsym --inhibited Ctrl+Alt+Left workspace prev
  bindsym --inhibited Ctrl+Alt+Right workspace next
  bindgesture swipe:4:up workspace number 1
  bindgesture swipe:4:left workspace next
  bindgesture swipe:4:right workspace prev

  # Media and brightness keys (F1/F2 brightness, F10-F12 sound on the MacBook keyboard).
  bindsym --locked XF86MonBrightnessUp exec brightnessctl -q set 5%+
  bindsym --locked XF86MonBrightnessDown exec brightnessctl -q set 5%-
  bindsym --locked XF86KbdBrightnessUp exec brightnessctl -q -d '*kbd_backlight*' set 10%+
  bindsym --locked XF86KbdBrightnessDown exec brightnessctl -q -d '*kbd_backlight*' set 10%-
  bindsym --locked XF86AudioRaiseVolume exec wpctl set-volume -l 1.0 @DEFAULT_AUDIO_SINK@ 5%+
  bindsym --locked XF86AudioLowerVolume exec wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%-
  bindsym --locked XF86AudioMute exec wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle

  # Lid: whatever the user picked in Settings → Battery & Power.
  bindswitch --locked --reload lid:on exec thinbook-lid

  # Emergency exits.
  bindsym --inhibited Ctrl+Alt+BackSpace exec swaynag -t warning -m 'Restart the ThinBook interface?' -B 'Restart' 'swaymsg exit'

  exec dbus-update-activation-environment --systemd WAYLAND_DISPLAY SWAYSOCK XDG_CURRENT_DESKTOP
  exec thinbook-idle
  exec thinbook-launcher-loop
''
