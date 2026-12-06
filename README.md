# ThinBook Air

**Turns a 2018 Intel MacBook Air into a cloud laptop.** It starts straight into a screen of your remote computers (Windows, Mac, Linux, servers). Click one and you're on it. The laptop does almost nothing itself, so it stays cool, quiet and lasts on battery.

![ThinBook home screen](docs/screenshots/home.png)

---

## Install it (about 20 minutes)

You need: the MacBook Air, a **USB-C stick (8 GB or bigger)**, or a normal stick with a USB-C adapter, and any other computer to make the stick.

**1. Make the USB stick**
- Download **`thinbook-live.iso`** from the [Releases page](../../releases/tag/latest).
- Write it to the stick with [balenaEtcher](https://etcher.balena.io): pick the file, pick the stick, click Flash.

**2. Let the Mac start from USB** (one time only)
- Turn the Mac on while holding **⌘ + R** until the Apple logo appears.
- Menu bar: **Utilities → Startup Security Utility**. Enter the Mac's password.
- Choose **No Security** and **Allow booting from external media**. Quit and shut down.

**3. Start ThinBook**
- Plug in the stick. Turn the Mac on while holding **⌥ (Option)**.
- Pick the orange **EFI Boot** drive. ThinBook starts. Everything works right away, but nothing is saved yet.

**4. Install it**
- ⚙️ **Settings → Network**: join your Wi-Fi.
- Click **Install to this Mac** in the blue bar at the top. Type `ERASE` and choose a password.
- Remove the stick and restart. From now on, type your password when it starts. That's it.

> Want macOS back? Hold **⌥ ⌘ R** at startup (Internet Recovery) and reinstall it.

---

## Make it yours

**Settings → Appearance**: Light, Dark or Auto (dark at night), plus an accent colour, a background picture, or a Pride theme (Pride, Trans, Lesbian, Bisexual, Non-binary, Asexual).

| | |
|---|---|
| ![Appearance settings](docs/screenshots/settings-appearance-dark.png) | ![Mountain lake background](docs/screenshots/home-image.png) |
| ![Trans theme](docs/screenshots/home-trans.png) | ![Pride theme](docs/screenshots/home-pride.png) |
| ![Night summit background](docs/screenshots/home-summit.png) | ![Dark mode](docs/screenshots/home-dark.png) |

---

## What you get

| | |
|---|---|
| ![Bluetooth](docs/screenshots/settings-bluetooth.png) | ![Edit a workspace](docs/screenshots/edit-workspace.png) |
| **Bluetooth**: AirPods, headphones, mice and keyboards. Open the AirPods case, hold the button, click Search | **Add a computer**: pick a name, icon, colour, how to connect, and save the password |
| ![Wi-Fi and VPN](docs/screenshots/settings-network.png) | ![Battery](docs/screenshots/settings-power.png) |
| **Wi-Fi and VPN** (WireGuard, Tailscale) | **Battery health**, what happens when you close the lid, auto-lock |
| ![Sound](docs/screenshots/settings-sound.png) | ![System](docs/screenshots/settings-system.png) |
| **Sound**: speakers, AirPods, microphone | **Updates**, temperature, fan, memory, backup and factory reset |

### Built-in terminal with Claude Code and Cursor

Click **Terminal** (or press **Ctrl + Alt + T**). Type `claude` to have Claude Code look into and fix a problem, or `cursor-agent` for Cursor's agent. Both only use memory and battery while they're open.

![Terminal](docs/screenshots/terminal.png)

> The full Cursor editor isn't included. It's built on Electron, which would use about 500 MB of RAM. Cursor's terminal agent gives you the same AI, much lighter.

### Shortcuts

| Do this | To |
|---|---|
| **Ctrl + Alt + Esc** or swipe **up with 4 fingers** | Go back to your workspaces from any session |
| **Ctrl + Alt + ← / →** or swipe **sideways with 4 fingers** | Switch between open sessions |
| **Ctrl + Alt + T** | Open the terminal |
| **⌘C / ⌘V** | Copy and paste on Windows and Linux too (⌘ acts as Ctrl, can be turned off) |

---

## Which connection to pick

| Remote computer | Pick | Notes |
|---|---|---|
| Windows PC or Windows Server (e.g. Contabo) | **RDP** | Best option: sound, microphone, clipboard, files, multiple monitors |
| Linux desktop or VPS | **RDP** | Install `xrdp` on it (or GNOME Remote Desktop) |
| Mac | **RustDesk** | Install RustDesk on the Mac. **VNC** also works with macOS Screen Sharing |
| Gaming PC or a PC with a graphics card | **Moonlight** | Install Sunshine on the PC. Lowest delay and smooth video |
| Server command line | **SSH** | Opens in the terminal; the session keeps running if the connection drops |

**Tip:** don't open RDP or VNC to the whole internet. Put a WireGuard VPN on your Contabo server, import its `.conf` file in **Settings → Network → VPN**, and connect through that.

---

## How it's built (for the curious)

- **NixOS** built from this repo. The whole system is defined in [`nix/`](nix/), so it can be rebuilt exactly. Updates can be rolled back: hold Space at startup to pick an older version.
- **t2linux kernel and drivers** for the T2 chip (keyboard, trackpad, sound, camera). Wi-Fi and Bluetooth firmware are taken from Apple's recovery image during the build.
- **sway**, set up as a kiosk with no desktop, so you only ever see the launcher or a remote session.
- **Launcher and Settings app** written in Rust with GTK4/libadwaita ([`launcher/`](launcher/)). No Electron, no web views.
- **Remote desktop clients:** FreeRDP 3, Moonlight, RustDesk, TigerVNC and OpenSSH. Each only runs while you're connected.
- Your disk is **encrypted** (LUKS2). The password at startup unlocks it.

The full research and design is in [`docs/feasibility-assessment.md`](docs/feasibility-assessment.md).

**Build it yourself:** `nix build .#iso`. GitHub Actions builds it automatically on every push and puts it on the Releases page.
**Re-take the screenshots:** `./tools/screenshots.sh`.

### Known limits
- **Sleep** on this Mac isn't fully reliable under Linux, so closing the lid **shuts it down** by default. It starts again in about 10 seconds, and your remote sessions keep running. You can switch to sleep in Settings → Battery & Power.
- The **built-in mic is quiet** under Linux; AirPods or a headset work better for calls.
- Connecting to **Macs** feels less smooth than Windows or Linux. Apple's sharing software is the limit.
- **Updates** download from this GitHub repo. If the repo is private, make it public (there are no secrets in it) or run `gh auth login` in the terminal first.
