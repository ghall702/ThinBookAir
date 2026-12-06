# ThinBook Air — Technical Feasibility Assessment

**Project:** Universal lightweight cloud laptop (thin client) on a 2018 Intel MacBook Air (MacBookAir8,1, Apple T2)
**Status:** Draft for review. Nothing has been implemented. Nothing on the MacBook has been changed.
**Date:** December 2026

---

## 0. Summary

**It is feasible.** The best approach is a **custom, image-built, minimal Linux system without a desktop environment**:

- the **t2linux kernel and drivers** (the new `t2bce` driver set),
- a **kiosk-style Wayland compositor** (sway, set up so it doesn't look like a desktop),
- a **small native launcher and settings app** written in Rust with GTK4/libadwaita,
- existing, mature **remote desktop clients** started by the launcher: FreeRDP 3, Moonlight, RustDesk, a VNC client, SSH.

I recommend **NixOS** as the base, so the whole system is one reproducible, versioned config with atomic updates, rollback and factory reset built in. Updates are built on a server, not on the Air. Minimal Debian with an image builder is the fallback (section 12).

**What will work well:**
- Keyboard, trackpad, Wi-Fi, Bluetooth, speakers, webcam, the Retina display, Thunderbolt and external displays all work under T2 Linux today.
- Windows over RDP (FreeRDP) is excellent and supports almost every feature you listed.
- Idle RAM under 500 MB, idle CPU under 2% and an OS under 4 GB are all achievable.

**The main risks (details in section 11):**
1. **Sleep and wake** on T2 Macs is listed upstream as *"partially working, model-dependent"*. This is the biggest unknown and must be tested on your Air first. A good fallback for an appliance: **power off on lid close**, since everything you're working on lives on the remote machine anyway.
2. **macOS as a remote host** is the weakest part. Apple's Screen Sharing is VNC with Apple extensions, and its best mode only works Mac-to-Mac. RustDesk or NoMachine is better, but nothing matches RDP.
3. **To boot Linux at all**, Secure Boot must be set to **"No Security"**. The T2 only trusts Apple and Microsoft Windows signatures. **This needs your approval** (section 9).
4. **Contabo VPSs have no GPU.** Windows and Linux desktops there are fine for office work, poor for video and motion, and can't host macOS (Apple's licence forbids it).

---

## 1. Operating system architectures

| # | Architecture | What it is | Verdict |
|---|---|---|---|
| A | **Minimal T2 Linux distro + conventional desktop** (e.g. Fedora/Ubuntu + GNOME in kiosk mode) | Install a t2linux-supported distro and lock the desktop down | Works, but heavy (GNOME uses about 1–1.5 GB of RAM at idle and runs many background services). Hard to make "invisible". |
| B | **Existing thin-client OS adapted to the Mac** (ThinStation, Porteus Kiosk, IGEL OS) | Use a purpose-built thin-client OS | **Not viable.** None have T2 support, so the internal keyboard, trackpad and audio would be dead. IGEL and Porteus are closed images with licence fees and no way to add T2 drivers. ThinStation can be rebuilt with a custom kernel, but its build system and UI are dated and you'd be maintaining T2 patches inside a niche build system. |
| C | **Minimal macOS + kiosk launcher** | Auto-login to a stripped macOS whose only login item is a full-screen launcher | Perfect hardware support. Fails on minimalism (about 3–4 GB idle RAM, Spotlight and other background services you can't fully remove) and on **security lifetime**: macOS 14 Sonoma is the last version for this Air, and its security updates are ending around now. Useful as a fallback and benchmark baseline. |
| D | **Custom Linux image without a desktop environment** (**recommended**) | Kernel + systemd + a few services + a kiosk compositor + your launcher, built from one config | Lightest, most appliance-like, reproducible. Needs the most integration work, though almost all components already exist. |
| E1 | ChromeOS Flex | Google's OS for old PCs | No T2 drivers (keyboard, trackpad and audio dead). Not viable. |
| E2 | Windows 11 + Boot Camp drivers + Windows App | Native Windows thin client | Windows 11 requires TPM 2.0, which this Mac doesn't have. Windows 10 has been out of support since Oct 2025. Heavy. Not viable. |
| E3 | Immutable Linux variants (Fedora Atomic/bootc, NixOS) | Same as D, built as an image with atomic updates | **This is how D should be built.** See section 12. |

---

## 2. Compatibility with the 2018 MacBook Air (MacBookAir8,1)

**Hardware:** Intel Core i5-8210Y (Amber Lake, 2 cores / 4 threads, 7 W), Intel UHD 617 graphics (Gen 9.5), 8 or 16 GB RAM, 13.3" 2560×1600 display, 2× Thunderbolt 3 / USB-C, a fan, Broadcom Wi-Fi/Bluetooth (BCM4355 or BCM4364 family; the t2linux firmware script detects which), and the T2 chip, which handles the keyboard, trackpad, audio, camera and SSD.

The table is based on the t2linux project's own status page and guides (Dec 2026). "Verify" means it must be confirmed on your specific Air in Phase 1.

| Component | Expected status | What's needed | Confidence |
|---|---|---|---|
| Internal SSD | ✅ Works | Upstream kernel since 5.4. Linux **cannot read macOS's APFS data volume**. | High |
| Internal keyboard | ✅ Works | `t2bce_vhci` (out-of-tree, in t2linux kernels). Load it in the initramfs so the keyboard works at a disk-encryption prompt. | High |
| Trackpad + gestures | ✅ Works, ⚠️ not macOS-quality | `t2bce`. No Force Touch, weaker palm rejection. libinput gives 2-finger scroll and 3/4-finger swipes; sway can bind gestures. | High |
| Wi-Fi | ✅ Works | Upstream `brcmfmac` + **firmware copied from macOS** (t2linux `firmware.sh`; "Method 5" works without macOS). Use **iwd**, not wpa_supplicant 2.11, which has a known Broadcom regression. | High |
| Bluetooth (incl. audio) | ✅ Works | Upstream. The known 2.4 GHz Wi-Fi interference bug affects BCM4377 models (2019+ MacBook Pros), not the 2018 Air. | Medium-high (verify) |
| Speakers / mic / headphone jack | ✅ Works, ⚠️ quiet mic | `t2bce_audio` + the `t2-better-audio` / UCM profile + PipeWire. The internal mic is quiet without Apple's signal processing. | High |
| Webcam | ✅ Works | `t2bce_vhci` (exposed as a standard USB webcam). | Medium-high (verify) |
| Retina display | ✅ Works | Upstream `i915`, 2× scaling in the compositor. | High |
| Display brightness | ✅ Expected | `intel_backlight`. Verify the brightness keys come through as normal key events. | Medium (verify) |
| Keyboard backlight | ⚠️ Verify | Exposed through the T2. Status on the 8,1 isn't clearly documented. | Medium-low |
| Battery level / charging | ✅ Works | ACPI + `applesmc`. Charging is handled by the hardware. An optional **charge limit (e.g. 80%)** needs the out-of-tree `applesmc-next` module; worth it for a mostly plugged-in appliance. | High / Medium |
| USB-C / Thunderbolt 3 | ✅ Works | Upstream. If devices misbehave, add `pcie_ports=native`. | High |
| External displays | ✅ Works | i915 over USB-C DisplayPort mode. The Air supports one 5K or two 4K external displays. | High |
| Lid detection | ✅ Works | ACPI. | High |
| **Sleep / wake** | ⚠️ **Partial, model-dependent** | `t2bce` improves this a lot over `apple-bce`. Needs kernel parameters `intel_iommu=on iommu=pt pm_async=off`. **Biggest risk; Phase 1 test.** | **Low until tested** |
| Hibernate | ⚠️ Possible | Needs a swap partition; generally works on T2 Macs with Secure Boot off. Slower to resume than a cold boot of a tiny system. | Medium |
| Fan control | ✅ Automatic | The Mac's power-management chip (SMC) controls the fan on its own. `t2fanrd` is **only needed to override the curve**, so leave it out unless testing shows a need. | High |
| Temperature sensors | ✅ Works | `coretemp` + `applesmc`. | High |
| Hardware video decoding | ✅ Works | Intel media driver (VA-API). See section 5. | High |
| Touch ID | ❌ Effectively no | Can only use fingers enrolled in macOS; enrolment isn't possible from Linux. Leave it out. | — |
| T2 video encoder (Sidecar) | ❌ No | Not needed. | — |

**Required T2-specific parts:**
- A t2linux kernel (Arch, Fedora, Debian/Ubuntu, Gentoo, or NixOS via `nixos-hardware`'s `apple-t2` module), which carries the `t2bce` modules.
- Kernel parameters `intel_iommu=on iommu=pt pm_async=off`.
- `t2bce_dma`, `t2bce_core` and `t2bce_vhci` loaded in the initramfs.
- Broadcom firmware extracted from macOS.
- The T2 audio profile.
- A udev rule to hide the T2's internal USB-Ethernet interface (`ac:de:48:00:11:22`).
- **Startup Security Utility:** Secure Boot → *No Security*. *Allow booting from external media* is also needed for USB installation and the external-SSD prototype. **Requires your approval.**

---

## 3. Remote desktop protocols and engines

### 3.1 Evaluation

| Engine | Licence | Best for | Latency | Client resources on the Air | HW decode on the Air | Image quality | Peripherals | Verdict |
|---|---|---|---|---|---|---|---|---|
| **RDP via FreeRDP 3** | Apache-2.0 | Windows (all), Linux (xrdp, GNOME Remote Desktop, KRdp) | Low | Low (C) | Yes, H.264 via FFmpeg/VA-API | Excellent (H.264 AVC444 keeps text sharp) | Audio, mic, clipboard, drives, USB*, webcam*, smart card, printers | **Main engine** |
| **Moonlight** (client) + **Sunshine** (host) | GPL-3.0 | Physical PCs with a GPU, low-latency or high-motion work | Very low | Low (Qt) | **Yes, zero-copy VA-API** | Excellent | Audio, gamepads, keyboard/mouse; no clipboard, files or mic in mainline | **Secondary engine** for GPU hosts |
| **RustDesk** | AGPL-3.0 | **macOS hosts**, machines behind NAT, mixed-OS remote access | Low–medium | Medium (Flutter UI, about 150–250 MB) | Optional (`hwcodec`) | Good | Clipboard, file transfer, audio; no mic or USB | **macOS engine** (self-hosted server) |
| **VNC** (TigerVNC / libvncclient-based client) | GPL | macOS Screen Sharing (with Apple's login method), Linux | Medium | Very low | No | Fair (no video codec) | Clipboard only | **Fallback / recovery** |
| macOS Screen Sharing (native) | Proprietary | Mac to Mac | Low (HEVC "High Performance" mode, Mac to Mac only) | — | — | — | — | Can only be reached as VNC from Linux |
| **NoMachine (NX)** | Proprietary, free for personal use | macOS / Linux hosts, good quality | Low | Medium; background daemon | Yes | Very good | Audio, mic, USB, printers, files | **Optional**, only if RustDesk is unsatisfying |
| **SPICE** (`remote-viewer`) | LGPL | VMs you run yourself on KVM / Proxmox | Low (LAN) | Low | Partly | Good | USB redirection, audio, clipboard | Optional, only if you self-host VMs. Contabo doesn't expose it. |
| **SSH** (+ Waypipe for single apps) | BSD/MIT | Servers, terminals, tunnels | — | Tiny | — | — | — | **Include** (terminal profile + tunnel transport) |
| Apache Guacamole | Apache-2.0 | Browser-based gateway | Medium | Needs a browser | — | Fair | Limited | **Excluded** (would need Chromium on the device) |
| Chrome Remote Desktop | Proprietary | — | — | Needs Chrome | — | — | — | **Excluded** (Chromium) |
| TeamViewer / AnyDesk | Proprietary, paid for commercial use | Remote support | Medium | Background daemons, telemetry | Partly | Good | Varies | **Excluded** by default |
| WebRTC (as a protocol) | — | Underlying transport in browsers and some tools | — | — | — | — | — | No mature native desktop client outside browsers. Moonlight and RustDesk cover the need. |
| X2Go / NX3 | GPL | Old Linux X11 sessions | Medium | Low | No | Fair | Audio, files | Superseded by xrdp + H.264 |

\* FreeRDP USB redirection (`/usb`) works for many devices but is not as reliable as on Windows clients. FreeRDP's webcam redirection (`/rdpecam`, FreeRDP 3.10+) needs a recent Windows 11 / Server 2025 host.

### 3.2 Recommended engine per host

| Host | Host-side software | Engine on the Air | Notes |
|---|---|---|---|
| Contabo **Windows Server** VPS | Built-in RDP, H.264 enabled via Group Policy | FreeRDP | Two admin sessions are included with no extra licence (section 10). |
| Physical **Windows 10/11 Pro** PC | Built-in RDP (Home edition can't host RDP) | FreeRDP; Moonlight if it has a GPU | |
| Contabo **Linux** VPS | **xrdp** (+ xorgxrdp, H.264 enabled) + XFCE or KDE | FreeRDP | No GPU, so encoding is software; fine for office work. |
| Physical **Linux** PC | GNOME Remote Desktop / KRdp (RDP), or Sunshine (if it has a GPU) | FreeRDP / Moonlight | GNOME Remote Desktop supports headless, persistent sessions. |
| Physical **Mac** | RustDesk host (or Screen Sharing for VNC fallback) | RustDesk / VNC | Reached over WireGuard or Tailscale. |
| **Cloud Mac** (e.g. Scaleway, MacStadium, AWS EC2 Mac) | Same as a physical Mac | RustDesk / VNC | Apple's licence requires a 24-hour minimum lease. |
| Windows 365 / Azure Virtual Desktop (optional) | Microsoft-managed | FreeRDP 3 (Azure AD login, Microsoft's gateway) | FreeRDP support for these is still maturing; treat as optional. |

### 3.3 Feature availability by protocol and host

| Feature | RDP → Windows | RDP → Linux (xrdp / GNOME) | RustDesk → macOS | VNC → macOS | Moonlight → Win/Linux GPU host | SSH |
|---|---|---|---|---|---|---|
| Retina / HiDPI scaling | ✅ (`/scale-desktop:200`) | ✅ GNOME / ⚠️ xrdp (set scaling inside the remote desktop) | ⚠️ Shows the host's resolution | ⚠️ | ✅ (stream at native resolution) | ✅ |
| Dynamic resolution | ✅ | ✅ | ❌ | ❌ | ⚠️ (Sunshine adjusts with helper scripts) | n/a |
| Multiple monitors | ✅ (`/multimon`) | ⚠️ (xrdp ✅, GNOME ⚠️) | ✅ (switch between them) | ❌ | ❌ (one stream) | n/a |
| Audio playback | ✅ | ✅ | ✅ | ❌ | ✅ | ❌ |
| Microphone | ✅ | ✅ (xrdp with PipeWire module) | ❌ | ❌ | ❌ | ❌ |
| Webcam | ⚠️ (newer hosts only) | ❌ | ❌ | ❌ | ❌ | ❌ |
| Clipboard | ✅ text, images, files | ✅ text, images | ✅ | ✅ text | ❌ | ✅ (terminal) |
| File transfer | ✅ (redirected drive) | ✅ (xrdp drive redirection) | ✅ | ❌ | ❌ | ✅ (scp/sftp) |
| USB redirection | ⚠️ | ❌ | ❌ | ❌ | ❌ (gamepads ✅) | ❌ |
| Persistent sessions | ✅ | ✅ | ✅ (it's the physical console) | ✅ | ✅ | ✅ (tmux) |
| Auto-reconnect | ✅ (`+auto-reconnect`) | ✅ | ✅ | Launcher restarts it | Launcher restarts it | Launcher restarts it |
| Keyboard mapping | Done locally (section 7.4) | Done locally | ✅ | ⚠️ | ✅ | ✅ |

**What this means for the "single polished interface" goal:** the launcher can be unified, but the experience inside a session can't be. Windows and Linux over RDP will feel the same. macOS will feel noticeably worse. That's a limit of Apple's host software, not something this project can fix.

---

## 4. Estimated local resource use

Estimates from typical figures for each component; to be measured in Phase 2.

### 4.1 Idle, launcher on screen

| Component | RSS (approx.) | Why it's needed |
|---|---|---|
| Kernel + t2bce + firmware | ~120–180 MB (incl. kernel buffers) | Hardware |
| systemd (PID 1), journald (RAM-only log), udevd, logind | ~25 MB | Boot, devices, power and lid events, session |
| NetworkManager (with iwd for Wi-Fi) | ~25 MB | Wi-Fi, Ethernet, WireGuard VPN behind one programmable interface the Settings app can talk to |
| BlueZ | ~5 MB | Bluetooth audio and input devices |
| PipeWire + WirePlumber | ~25–35 MB | Audio, Bluetooth audio, mic |
| UPower | ~8 MB | Battery state for the UI |
| sway (compositor) | ~30–50 MB | Display, input, multi-monitor, shortcuts |
| Launcher (Rust + GTK4) | ~60–90 MB | User interface |
| **Total** | **~300–450 MB** | Under the **500 MB target** |
| Optional: Tailscale | +40–60 MB, periodic wake-ups | Only if chosen over plain WireGuard |

### 4.2 During a session

| Session | Extra RAM | Extra CPU on the i5-8210Y (estimate) |
|---|---|---|
| FreeRDP, 2560×1600, office work, H.264 hardware decode | +150–300 MB | 3–10% (mostly frame copies and colour conversion) |
| FreeRDP, same, software decode | +150–300 MB | 15–40%; **fans likely spin up** with video |
| Moonlight 1440p60, VA-API zero-copy | +100–200 MB | 3–8% |
| RustDesk (Flutter UI) | +150–250 MB | 10–25% depending on codec and hardware-decode support |
| VNC | +30–60 MB | 2–15% (depends on screen activity) |

**Running sessions in the background:** keeping several sessions open makes switching instant, but each one costs RAM and may keep decoding. Suggested default: keep at most 2 sessions running, and disconnect others after an idle timeout (the remote session stays alive on the server).

### 4.3 Storage

| Base | Expected size on disk |
|---|---|
| Debian minimal + parts above | ~1.8–2.8 GB |
| NixOS (one generation) | ~2.5–3.5 GB; a second generation for rollback adds ~0.3–1 GB (shared files are de-duplicated) |

The biggest single saving is **trimming `linux-firmware`**, which is over 1 GB uncompressed. Keep only the i915 and Broadcom firmware. **Under 4 GB is achievable.**

### 4.4 Boot time

| Stage | Estimate |
|---|---|
| Apple firmware + T2 startup until the bootloader starts | ~4–7 s (**can't be changed**) |
| systemd-boot → kernel → initramfs | ~1.5–3 s |
| userspace → sway → launcher | ~2–4 s |
| **Total power-on to launcher** | **~8–14 s** (target 15 s: achievable, but the firmware stage is outside our control) |

Disk encryption with a password typed at boot adds however long you take to type it (section 9).

---

## 5. Hardware video decoding

The UHD 617 (Gen 9.5) with Intel's media driver (`intel-media-driver`, VA-API) can decode:

| Codec | Hardware decode | Relevance |
|---|---|---|
| H.264 (4:2:0) | ✅ up to 4K | RDP's H.264 modes, Moonlight, RustDesk |
| HEVC / H.265 Main and Main10 (4:2:0) | ✅ | Moonlight, RustDesk, experimental RDP HEVC in FreeRDP 3.34+ |
| HEVC 4:4:4 | ❌ (needs Gen 11+) | Sharper text in Moonlight's 4:4:4 mode — not available here |
| VP9 (8/10-bit) | ✅ | RustDesk |
| AV1 | ❌ | Software decode would be too heavy on this CPU — **avoid AV1** |

**How each engine uses it:**
- **Moonlight** decodes on the GPU and hands frames straight to the display without copying ("zero-copy"). This is the most efficient path available.
- **FreeRDP 3** decodes H.264 through FFmpeg with hardware acceleration on by default. RDP's sharp-text mode (AVC444) is made of two normal H.264 streams, so it can also be hardware-decoded. However, FreeRDP copies each frame back into main memory before drawing it, so it is **not** zero-copy. On a 2-core 7 W CPU, that copy and colour conversion is the main client-side cost. **Phase 2 must measure** hardware vs software decode with AVC420 and AVC444.
- **RustDesk** has optional hardware decoding; how well it works on Linux varies. Measure it.
- **VNC** has no video codec and never uses hardware decoding.

**Server side:** Contabo VPSs have no GPU, so the server encodes H.264 in software. Windows Server does this well for office work. For smooth video, use a physical PC with a GPU (via Moonlight or RDP with GPU encoding) or a GPU cloud instance.

---

## 6. Heat and battery

- **CPU:** 7 W Amber Lake. At idle with an efficient system the whole package should be around 1–2 W, and the 2018 Air's fan is normally off at that level. The fan is controlled by the Mac's own power-management chip; no Linux fan software is needed by default.
- **What drives heat in this design:** almost entirely **video decoding and frame copies** during sessions. Hardware decode is mandatory for staying cool. Lower frame rates help a lot (30 fps for office profiles; 60 fps only where needed).
- **Power settings to apply:** Intel GPU power saving (panel self-refresh, framebuffer compression — check stability), PCIe power saving (ASPM), USB autosuspend (except input devices), `powerprofilesd` **not** included (use fixed settings instead), Wi-Fi power save on, Bluetooth off unless in use, journald logging to RAM only, `noatime`, no file indexing, no background updates.
- **Battery expectations** (assuming a healthy battery; check its cycle count and capacity first):
  - Idle at the launcher, brightness ~40%: ~3.5–5 W → **10–13 h**
  - RDP office work: ~5–7 W → **7–10 h**
  - Video in the remote session: ~7–10 W → **5–7 h**
- **Sleep:** if suspend proves unreliable, the appliance-friendly fallback is **power off on lid close** (cold boot in ~10–14 s, sessions continue on the servers). A good suspend that loses Wi-Fi on resume would be worse.
- **Charge limit:** an optional 80% limit (via `applesmc-next`) protects the battery if the Air spends most of its time plugged in.

---

## 7. Languages and interface frameworks

### 7.1 Compositor (the display layer)

| Option | Pros | Cons | Pick |
|---|---|---|---|
| **sway** (minimal config, no bar, no title bars, all windows full-screen) | Mature; per-display scaling; multiple monitors; a **shortcut that still works while a remote session has grabbed the keyboard**; trackpad gestures; can be controlled by the launcher | It's a tiling window manager, so it needs configuring to behave like a kiosk | **Yes** |
| cage | Purpose-built kiosk, tiny | Runs one app only; no reliable "return to launcher" shortcut or session switching | No |
| labwc | Light, stacking windows | Fewer of the features listed above | Backup |
| gamescope | Built for full-screen apps | Designed for games; more GPU use | No |
| Custom compositor (Rust/Smithay) | Total control | Months of work; reinvents sway | No |
| X11 + window manager (Openbox, etc.) | Simple | Poor HiDPI and per-monitor scaling, weaker security, worse frame timing | No |

### 7.2 Launcher and Settings app

| Option | Idle RAM | Polish & accessibility | Notes | Pick |
|---|---|---|---|---|
| **Rust + GTK4 / libadwaita** | ~60–90 MB | Excellent: modern look, screen reader, HiDPI, on-screen keyboard and input methods | Rust bindings are mature; strong existing widgets for lists, forms and settings | **Yes** |
| C++ + Qt6 / QML | ~80–120 MB | Excellent | Shares Qt with Moonlight; heavier tooling | Alternative |
| Rust + Slint | ~20–40 MB | Good, accessibility improving | Lightest polished option; fewer ready-made widgets | Alternative if RAM is tight |
| Rust + iced | ~30–50 MB | Fair | Younger; weaker accessibility | No |
| Electron / Tauri / Flutter / web UI | — | — | Excluded by your requirements (Tauri uses a web view) | No |

**Why Rust:** memory-safe for code that handles passwords and network input, builds to a single program with no runtime, has good libraries for talking to system services and controlling sway, and fits NixOS builds.

### 7.3 Launcher design

- **Workspace profiles:** name, icon, protocol, host, port, user, a reference to the stored password, display/scaling options, audio/mic/clipboard/drive options, keyboard mapping, "connect at startup" flag, and which VPN to bring up first. Stored as plain text files (TOML), backed up as one bundle.
- **Session manager:** starts the client program, parses its exit code and log output, retries with increasing delays, reconnects after wake or network changes, and puts each session on its own sway workspace.
- **Return to selector:** a sway shortcut that works even while a remote session has the keyboard (configurable; default Ctrl+Alt+Esc), plus an optional 4-finger swipe.
- **Unreachable hosts:** a quick check before connecting (VPN up? DNS? port open?), shown as a clear status card instead of a client error dialog.
- **Diagnostics view:** Wi-Fi strength, VPN state, ping and round-trip time to the host, active codec, battery draw, temperatures, fan speed.

### 7.4 Keyboard mapping (Mac keyboard to each host)

Handled locally in sway, switched automatically by the launcher when you focus a session:
- **Windows / Linux hosts:** ⌘ → Ctrl (optional), Option → Alt, Fn+⌫ → Delete, a dedicated key combo for Ctrl+Alt+Del.
- **macOS hosts:** pass keys straight through (⌘ stays ⌘).

---

## 8. System services and dependencies

Every item has a reason; anything not listed is left out.

| Package / service | Reason | Runs all the time? |
|---|---|---|
| t2linux kernel (with `t2bce`), trimmed firmware, Intel microcode | Hardware + security fixes | — |
| systemd, systemd-boot, journald (RAM-only), udevd, logind | Boot, devices, lid and power events | Yes |
| NetworkManager + iwd | Wi-Fi (iwd avoids the Broadcom bug), Ethernet, WireGuard; one interface for the Settings app | Yes |
| BlueZ | Bluetooth audio and input | Yes (radio off when not in use) |
| PipeWire + WirePlumber | Audio, Bluetooth audio, mic | Yes |
| UPower | Battery information | Yes |
| sway | Display, input | Yes |
| Launcher (+ secret store, see section 9) | User interface | Yes |
| FreeRDP 3 | RDP engine | Only during sessions |
| moonlight-qt | GPU-host streaming engine | Only during sessions |
| RustDesk client | macOS engine | Only during sessions |
| VNC client | Fallback engine | Only during sessions |
| OpenSSH client + a light terminal (`foot`) | SSH profiles, recovery | Only when used |
| intel-media-driver + FFmpeg libraries | Hardware video decoding | — |
| nftables | Firewall (rules loaded at boot, nothing left running) | No |
| fwupd | **Not needed**: Mac firmware only updates through macOS | — |
| t2fanrd | **Only if** testing shows the default fan behaviour is bad | No |
| Tailscale | Optional | Only if enabled |
| **Left out:** desktop environment, display manager (sway starts automatically on tty1), file indexing, printing, avahi/mDNS (unless needed for discovering local Macs), flatpak, snapd, any package manager running in the background, telemetry, crash reporters | | |

---

## 9. Security design

1. **Boot security (needs your approval).**
   - The T2 only allows Apple and Microsoft Windows signed boot code, so **Secure Boot must be "No Security"** to boot Linux. The Linux "shim" route doesn't help, because the T2 doesn't trust the certificate it's signed with.
   - To make up for this:
     - set an **Apple firmware password**, which blocks booting other disks or changing security without it,
     - use **full-disk encryption (LUKS2)**,
     - keep the macOS recovery path (⌘R / internet recovery, always available) as the root of trust for repairs.
2. **Disk encryption and passwords.** There's **no TPM** usable by Linux on this Mac, so encryption can't unlock automatically and securely. You have to pick one of:
   - **(Recommended)** Enter a passphrase at boot (the keyboard works there thanks to early-loaded `t2bce`). This one entry unlocks the disk *and* the stored remote-desktop passwords. Auto-connect to the default workspace then happens straight after.
   - No disk encryption, with stored passwords encrypted under a short PIN asked at startup. Weaker against someone who takes the laptop.
   - No secret at all — only acceptable if no passwords are stored (e.g. hosts that use keys or ask every time).

   **"Encrypted passwords + automatic connection at power-on with no input" isn't possible without a TPM.** One input at boot is the honest minimum.
3. **Password storage:** a lightweight Secret Service implementation (`oo7` daemon, Rust; or gnome-keyring as fallback), unlocked at login. Passwords are passed to FreeRDP through standard input, never on the command line where other processes could see them. SSH uses keys (stored or on a hardware key).
4. **Certificate checking:** RDP: pin each host's certificate on first connection and **refuse if it changes**, never "ignore certificate". SSH: known hosts with strict checking. RustDesk: pin the server key.
5. **Network:**
   - **Default:** kernel WireGuard through NetworkManager. Zero background CPU, nothing to run. A Contabo VPS (or your router) acts as the hub, and no remote desktop port is exposed to the internet.
   - **Optional Tailscale** (or self-hosted Headscale) for physical machines behind NAT where WireGuard is awkward.
   - **On every host:** RDP / VNC / RustDesk only listen on the VPN, with the host firewall and the Contabo firewall blocking those ports publicly.
6. **Local firewall:** nftables blocks all incoming traffic except replies, plus DHCP and the VPN.
7. **Updates:**
   - Signed system images built on a server.
   - NixOS: a signed package cache + atomic switch + automatic rollback if a new version fails to boot.
   - Updates are manual or scheduled, never in the background during sessions.
8. **Session locking:** lock after a set idle time, on lid close and on wake, using a lock screen (`swaylock` or a launcher-drawn lock screen) with the device PIN. Remote sessions keep their own locks.
9. **Recovery is protected too:** the recovery boot entry still needs the disk passphrase, and the firmware password stops anyone booting a different OS.

---

## 10. Licensing and ongoing costs

| Item | Licence / cost | Notes |
|---|---|---|
| Linux base, sway, FreeRDP, Moonlight, Sunshine, RustDesk, xrdp | Free / open source | AGPL (RustDesk) and GPL only matter if you distribute modified versions |
| t2linux drivers | GPL, free | Out-of-tree, so kernel updates follow the t2linux release schedule |
| Wi-Fi firmware | Apple, extracted locally | **Don't put it in a distributable image**; extract it on the device (t2linux `firmware.sh`) |
| Contabo Windows Server VPS | VPS price + Contabo's monthly Windows licence fee | Includes **2 simultaneous admin RDP sessions**. More users, or the Remote Desktop Session Host role, need **RDS CALs** (not included; the 120-day grace period is not a free allowance). One person: no CALs needed. |
| Windows 10/11 *desktop* in the cloud | Microsoft doesn't allow Windows client OS on shared cloud hardware without special licensing | Contabo offers Windows Server only. Windows Server is fine for most work, but some consumer apps refuse to run on it. |
| Windows 365 / Azure Virtual Desktop | Monthly per-user | Optional, paid |
| Contabo Linux VPS | VPS price only | |
| **macOS hosting** | Apple's licence: Apple hardware only; up to 2 macOS VMs per Mac; cloud leasing has a **24-hour minimum**, one customer at a time | **Contabo can't host macOS.** Cheapest: a Mac you already own (e.g. a Mac mini at home) over WireGuard. Cloud: Scaleway Mac mini (24 h minimum), MacStadium, AWS EC2 Mac (expensive dedicated hosts). |
| Tailscale | Free personal plan | Or self-hosted Headscale (free) |
| NoMachine | Free for personal use | Optional |
| Build server for updates | Can share an existing Contabo Linux VPS (~4 vCPU+), or free CI | Avoids compiling on the Air |

**Lowest recurring cost:** one Contabo Linux VPS (Linux desktop + WireGuard hub + update build server) + your own physical Windows PC / Mac where you have them. Add a Contabo Windows VPS only if you need Windows away from those machines.

---

## 11. Hardware limits and possible blockers

| # | Risk | Severity | Mitigation |
|---|---|---|---|
| 1 | Sleep/wake unreliable on MacBookAir8,1 | High | Test first (Phase 1). Fallbacks: hibernate, or power off on lid close. |
| 2 | T2 drivers are out-of-tree and could lag kernel releases | Medium | Use t2linux-maintained kernels; pin versions; NixOS rollback. `t2bce` is being prepared for mainline; FreeBSD already ported `apple_bce` in mid-2026, a sign it's well understood. |
| 3 | Secure Boot must be off | Medium | Firmware password + LUKS (section 9). Needs your approval. |
| 4 | FreeRDP hardware decoding isn't zero-copy | Medium | Measure; cap frame rate; prefer AVC420 + 30 fps for office profiles if AVC444 costs too much CPU. |
| 5 | macOS host quality | Medium | RustDesk with H.264/HEVC; accept limits; NoMachine as an alternative. |
| 6 | Contabo has no GPU | Medium | Fine for office work; video/motion needs a GPU host + Moonlight. |
| 7 | Quiet internal mic | Low | Use a Bluetooth or USB headset for calls. |
| 8 | Trackpad less refined than macOS | Low | libinput tuning; palm-rejection settings. |
| 9 | Wi-Fi firmware must be extracted from Apple software | Low | One-time step during installation; keep macOS until it's done. |
| 10 | Age of the hardware: battery wear, butterfly keyboard | Unknown | Check battery cycles and capacity in macOS before starting. |
| 11 | Mac firmware updates need macOS | Low | Keep a small macOS partition (recommended) or accept frozen firmware. |
| 12 | Older macOS on this Air will soon stop getting updates | Low (only matters if macOS is kept for fallback) | Used only for firmware/recovery, offline otherwise. |

---

## 12. Architecture comparison

Scores are 1–5 (5 = best).

| Criterion | A: Distro + desktop | B: Thin-client OS | C: Minimal macOS | **D: Custom image, no desktop** |
|---|---|---|---|---|
| Hardware support on the 2018 Air | 4 | 1 | **5** | 4 |
| Idle RAM / CPU | 2 | 4 | 1 | **5** |
| Heat / battery | 3 | ? | 4 | **4–5** |
| Appliance-like experience | 2 | 4 | 3 | **5** |
| Remote desktop quality (Windows) | 5 | 3 | 5 | **5** |
| Remote desktop quality (macOS) | 3 | 1 | **5** | 3 |
| Reproducible build / recovery | 2 | 3 | 2 | **5** (NixOS) |
| Security support lifetime | 5 | ? | **1** | 5 |
| Implementation effort (5 = least) | 4 | 1 | 4 | 2 |
| **Overall** | 30 | — | 30 | **38–39** |

**Choosing the base for D:**

| | **NixOS (recommended)** | Debian 13 minimal + mkosi | Fedora Atomic / bootc |
|---|---|---|---|
| T2 support | `nixos-hardware` `apple-t2` module | t2linux apt repository | t2linux COPR repository |
| Whole system from one config | ✅ Built in | ✅ (image builder) | ✅ (container-style build) |
| Atomic updates / rollback | ✅ Built in, per boot entry | Needs A/B partitions | ✅ |
| Factory reset | Easy (rebuild from config, wipe user data) | Easy with an image | Easy |
| Learning curve | Steep | Gentle | Moderate |
| Risk | Custom T2 kernel may not be in the public package cache → **build on the Contabo VPS / CI**, never on the Air | Updates less atomic | Larger base image |

---

## 13. Recommendation

**Architecture D on NixOS:** t2linux kernel (`t2bce`) → systemd + NetworkManager/iwd + PipeWire + BlueZ → sway (kiosk config) → Rust/GTK4 launcher and settings → FreeRDP 3 / Moonlight / RustDesk / VNC / SSH started on demand, over WireGuard (Tailscale optional).

```
┌───────────────────────────── MacBook Air 2018 ─────────────────────────────┐
│  Launcher + Settings (Rust/GTK4)   ◄─ controls ─►   sway (kiosk config)    │
│       │ starts and watches                                                 │
│       ├── FreeRDP 3 ──────────── RDP ─────────┐                            │
│       ├── Moonlight ─────────── GameStream ───┤                            │
│       ├── RustDesk ──────────── RustDesk ─────┤   all over WireGuard       │
│       ├── VNC client ────────── VNC ──────────┤   (Tailscale optional)     │
│       └── foot + ssh ────────── SSH ──────────┘                            │
│  NetworkManager+iwd · PipeWire · BlueZ · UPower · logind · nftables        │
│  t2linux kernel (t2bce) · i915 + VA-API · brcmfmac · applesmc              │
└────────────────────────────────────────────────────────────────────────────┘
        │                    │                         │
  Contabo Windows      Contabo Linux VPS          Home PC / Mac
  Server (RDP)         (xrdp, WireGuard hub,      (RDP / Sunshine /
                        update build server)        RustDesk)
```

**Why:**
1. It's the only option that meets **both** the minimalism targets and long-term security support.
2. It reuses mature parts for everything difficult: drivers (t2linux), display (sway), protocols (FreeRDP, Moonlight, RustDesk). New code is limited to the launcher, settings and system config.
3. NixOS gives you the reproducible image, persistent config, backup and restore, factory reset, signed updates and rollback **as built-in features** rather than custom work.
4. The macOS-host weakness exists in every option except C, and C fails on security lifetime and resource use.

**Also recommended:**
- **Keep macOS** on a small partition (~40 GB): it's needed for Mac firmware updates and the Wi-Fi firmware, and it's a fallback.
- **Build the prototype on an external USB-C SSD first.** The internal disk stays untouched until the design is proven.

---

## 14. Phased roadmap

Each phase ends with a review. **No changes to the MacBook without your explicit approval at the points marked 🔒.**

| Phase | Work | Output | Approval needed |
|---|---|---|---|
| **0. Prepare** | In macOS: record battery health, take a Time Machine backup, run the t2linux firmware script (copies Wi-Fi firmware to a file, changes nothing). Decide on NixOS vs Debian, and WireGuard vs Tailscale. | Baseline report | Your decisions |
| **1. Hardware check (no install)** | 🔒 Change Startup Security (No Security + external boot) and set a firmware password. Boot a t2linux **live USB**. Run the section 2 checklist, especially **sleep/wake ×50**, audio, camera, Bluetooth audio, external display, hardware decoding (`vainfo`). | Compatibility report for **your** Air | 🔒 Boot security change |
| **2. Prototype on external SSD** | Minimal NixOS image with sway + FreeRDP + Moonlight + RustDesk, plain scripted launcher. Measure everything in section 15. Connect to one Windows and one Linux host. | Measured resource/heat/battery numbers; go/no-go | — |
| **3. Hosts and network** | Set up the WireGuard hub (Contabo Linux), xrdp on Linux VPS, RDP + H.264 on Windows, RustDesk on a Mac; firewall all of them to VPN-only. | Host setup scripts/docs | Changes on your servers |
| **4. Launcher and Settings app** | Rust/GTK4: profiles, password store, session manager, reconnect, diagnostics, settings pages (network, Bluetooth, display, audio, input, power, VPN, updates, recovery). | v0.1 of the app | Design review |
| **5. Hardening and maintenance** | LUKS, lock screen, certificate pinning, nftables; update pipeline (build on server, signed cache), rollback, factory reset, config backup/restore, recovery boot entry. | Release candidate on external SSD | — |
| **6. Install to internal SSD** | 🔒 Shrink macOS (non-destructive, from Disk Utility), install alongside macOS, boot menu defaults to the thin client. | Installed appliance | 🔒 Disk changes |
| **7. Polish** | Icons, startup screen, accessibility review, multi-monitor, gestures, optional Tailscale/NoMachine/SPICE profiles. | v1.0 | — |

---

## 15. Testing and benchmarking

**Tools:**
- `turbostat` (CPU package power and sleep states), `powertop`, `intel_gpu_top` (video decoder load), `pidstat`/`top`, `smem` (RAM per process),
- `systemd-analyze` (boot time), `upower` / battery power draw logs, `applesmc` fan speed and `coretemp` temperature logs (logged every 5 s to a RAM disk),
- `tc netem` (simulate bad networks), a 240 fps phone camera for input-to-screen latency.

**Comparison baseline:** run the same tests on **macOS with the Windows App (Microsoft's RDP client)** on the same Air. This tells us whether the Linux build is actually better than just using macOS.

| Test | Method | Target |
|---|---|---|
| Idle CPU | Launcher on screen, 30 min, `pidstat` | < 2% average |
| Idle RAM | `smem` after 10 min | < 500 MB |
| Disk use | `du` system + one rollback copy | < 4 GB (excl. user data) |
| Boot time | Stopwatch from power button + `systemd-analyze` | ≤ 15 s to launcher (incl. firmware) |
| Idle fan | Fan RPM log, 30 min, 20–24 °C room | Fan at minimum / off |
| Office work | Scripted typing + scrolling in Word/browser over RDP, 30 min | CPU < 15%, fan at minimum, power < 7 W |
| Video | 1080p video in the remote session, 10 min, hardware vs software decode | Report frames per second, CPU, watts, fan |
| Battery | Full charge → 10% with idle and office loops | Hours per scenario vs macOS baseline |
| Latency | Key press → pixel change on camera, LAN and Contabo | Report median / 95th percentile |
| Reconnect | Turn Wi-Fi off/on, switch networks, suspend/resume ×50 | Session back in < 10 s, no manual steps |
| Sleep | 50 suspend/resume cycles + overnight drain | 0 failures; overnight drain < 3% |
| Features | The section 3.3 table, item by item, per host | Matrix of pass/fail |
| Security | Port scan of device and hosts from outside; certificate-change test; locked-screen test | Nothing exposed; changed certificates refused |
| Recovery | Factory reset, rollback, restore from backup, recovery boot | Each works without a shell |

---

## 16. Assumptions to challenge

1. **"One polished interface for all three OSs"** — the launcher, yes; the sessions, no. RDP (Windows and Linux) will be excellent; macOS will be noticeably worse because of what Apple offers on the host side.
2. **"Like Windows 365 Link"** — that device uses a Microsoft cloud with GPU-assisted encoding and an OS tuned for one protocol. With Contabo's GPU-less VPSs, office work will feel similar, but video and fast motion won't.
3. **"Encrypted passwords + automatic connection at startup"** — without a TPM, one passphrase/PIN at boot is the minimum.
4. **"Boot in 15 s"** — achievable, but about 5 s is Apple firmware we can't speed up.
5. **"No fan at idle"** — very likely. "Minimal fan during office work" depends on FreeRDP's hardware-decoding efficiency (to be measured).
6. **"Webcam/USB redirection"** — only realistic for Windows hosts over RDP.
7. **"Sleep and wake"** — not guaranteed. A power-off-on-lid-close design may be more reliable *and* simpler.
8. **"No Chromium"** — this excludes Chrome Remote Desktop, the Guacamole client and Microsoft's web clients. Fine, but intentional.
9. **RustDesk's client uses Flutter.** It's compiled, not a web/Electron app, but it's heavier than the other clients. It's the best open-source option for macOS hosts; NoMachine is the closed-source alternative.
10. **macOS on Contabo** — not possible legally or technically. Use your own Mac or a 24-hour-minimum Mac cloud lease.

---

## 17. Decisions needed from you before implementation

1. Approve the **recommended architecture (D on NixOS)**, or pick Debian + mkosi.
2. Approve, when we get to Phase 1, changing **Startup Security to "No Security" + external boot**, and setting a **firmware password**.
3. **Keep macOS** on a small partition? (recommended)
4. Sleep fallback preference: **hibernate** or **power off on lid close**?
5. Disk encryption: **passphrase at boot** (recommended) vs PIN-only vs none.
6. VPN: **WireGuard only** (lightest), or Tailscale as well?
7. Which hosts do you actually have today (Contabo Windows? Linux? a physical Mac? a PC with a GPU?) — this sets the Phase 3 order.
8. Optional proprietary clients (NoMachine, AnyDesk, TeamViewer): include or leave out?

---

## Sources

- t2linux wiki — hardware status (`docs/state.md`), post-install, Wi-Fi/Bluetooth, audio and fan guides: <https://github.com/t2linux/wiki> (live site: <https://wiki.t2linux.org/state>)
- t2bce driver stack (successor to apple-bce): <https://github.com/deqrocks/t2bce>
- apple-bce staging submission (LKML, March 2025): <https://lkml.iu.edu/hypermail/linux/kernel/2503.1/00657.html>
- FreeBSD apple_bce driver commit (June 2026): <https://lists.freebsd.org/archives/dev-commits-src-all/2026-June/074809.html>
- brcmfmac Apple T2 support series: <https://lore.kernel.org/lkml/20220104072658.69756-1-marcan@marcan.st/>; BCM4364/4355 regression report (kernel 6.13): <https://lkml.iu.edu/hypermail/linux/kernel/2501.2/04270.html>
- T2 suspend discussion: <https://github.com/t2linux/T2-Ubuntu-Kernel/issues/53>
- FreeRDP man page (H.264 backends, hardware decoding options): <https://man.archlinux.org/man/extra/freerdp/freerdp3.7.en>; FreeRDP 3.11 release: <https://www.freerdp.com/2025/02/06/3_11_0-release>; FreeRDP 3.34 (HEVC/AV2): <https://phoronix.com/news/FreeRDP-3.34-Released>
- Contabo — Windows Server licence and RDS CALs: <https://contabo.com/blog/windows-server-license-vps/>; more RDP sessions: <https://help.contabo.com/support/solutions/articles/103000268826-can-i-add-more-remote-desktop-connections-to-my-server->
- Sunshine headless setup: <https://sunshinestream.readthedocs.io/en/latest/about/guides/linux/headless_ssh.html>
