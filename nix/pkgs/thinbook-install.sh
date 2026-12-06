# ThinBook installer — erases the Mac's internal SSD and installs the prebuilt ThinBook system
# that ships inside the USB image (no downloading or compiling needed).
#
# Layout:  1 GiB EFI  |  swap (LUKS, for hibernate)  |  root (LUKS2, ext4)

if [ "$(id -u)" -ne 0 ]; then exec sudo "$0" "$@"; fi

bold=$'\e[1m'; red=$'\e[31m'; green=$'\e[32m'; dim=$'\e[2m'; reset=$'\e[0m'
say() { printf '%s\n' "$*"; }
die() { say "${red}${bold}Stopped:${reset} $*"; say "Nothing else was changed. Press Enter to close."; read -r _; exit 1; }

system=$(cat /etc/thinbook/install-system 2>/dev/null || true)
src=$(cat /etc/thinbook/install-source 2>/dev/null || true)
[ -n "$system" ] && [ -e "$system" ] || die "this USB stick doesn't contain an installable system."

# The T2 SSD is always an NVMe drive. Never pick the USB stick we booted from.
boot_disk=$(lsblk -no PKNAME "$(findmnt -no SOURCE /iso 2>/dev/null || echo /dev/null)" 2>/dev/null || true)
disk=""
for d in /dev/nvme0n1 /dev/nvme1n1; do
  if [ -b "$d" ] && [ "$(basename "$d")" != "$boot_disk" ]; then disk=$d; break; fi
done
[ -n "$disk" ] || die "couldn't find the Mac's internal SSD."
size=$(lsblk -dno SIZE "$disk")
model=$(lsblk -dno MODEL "$disk" | xargs || true)

printf "\033[2J\033[H"
say ""
say "  ${bold}Install ThinBook${reset}"
say ""
say "  This will ${red}${bold}erase everything${reset} on:  ${bold}$disk${reset}  ($size ${model:+— $model})"
say "  including macOS. macOS can be restored later with Internet Recovery (⌥⌘R at startup)."
say ""
read -r -p "  Type ERASE to continue: " answer
[ "$answer" = "ERASE" ] || die "cancelled."

say ""
say "  Choose a password. You'll type it ${bold}every time the Mac starts${reset} and to unlock the screen."
while true; do
  read -r -s -p "  Password: " pw1; say ""
  read -r -s -p "  Again:    " pw2; say ""
  if [ -z "$pw1" ]; then say "  It can't be empty."; continue; fi
  if [ "$pw1" != "$pw2" ]; then say "  They didn't match — try again."; continue; fi
  if [ ${#pw1} -lt 6 ]; then say "  Use at least 6 characters."; continue; fi
  break
done

ram_gib=$(( ( $(grep MemTotal /proc/meminfo | awk '{print $2}') + 1048575 ) / 1048576 ))
[ "$ram_gib" -ge 4 ] || ram_gib=8

say ""
say "${dim}Partitioning…${reset}"
swapoff -a || true
umount -R /mnt 2>/dev/null || true
cryptsetup close root 2>/dev/null || true
cryptsetup close swap 2>/dev/null || true
wipefs -af "$disk" >/dev/null
sgdisk --zap-all "$disk" >/dev/null
sgdisk -n1:0:+1G -t1:EF00 -c1:thinbook-efi \
       -n2:0:+"${ram_gib}"G -t2:8309 -c2:thinbook-swap \
       -n3:0:0 -t3:8309 -c3:thinbook-root "$disk" >/dev/null
udevadm settle
sleep 1
part() { echo "/dev/disk/by-partlabel/$1"; }

say "${dim}Encrypting…${reset}"
printf '%s' "$pw1" | cryptsetup luksFormat --type luks2 --batch-mode --key-file=- "$(part thinbook-root)"
printf '%s' "$pw1" | cryptsetup luksFormat --type luks2 --batch-mode --key-file=- "$(part thinbook-swap)"
printf '%s' "$pw1" | cryptsetup open --allow-discards --key-file=- "$(part thinbook-root)" root
printf '%s' "$pw1" | cryptsetup open --allow-discards --key-file=- "$(part thinbook-swap)" swap

say "${dim}Formatting…${reset}"
mkfs.vfat -F32 -n THINBOOK "$(part thinbook-efi)" >/dev/null
mkfs.ext4 -q -L thinbook /dev/mapper/root
mkswap -q -L swap /dev/mapper/swap

mount -o noatime /dev/mapper/root /mnt
mkdir -p /mnt/boot
mount -o fmask=0077,dmask=0077 "$(part thinbook-efi)" /mnt/boot

say "${dim}Installing (copying from the USB stick, a few minutes)…${reset}"
nixos-install --system "$system" --no-root-passwd --no-channel-copy || die "the install step failed (see above)."

say "${dim}Setting up…${reset}"
# Login/lock-screen password for the 'thin' user = the disk password.
printf 'thin:%s\n' "$pw1" | nixos-enter --root /mnt -c 'chpasswd' >/dev/null 2>&1 || true
# Keep Wi-Fi networks joined during the live session.
if compgen -G "/etc/NetworkManager/system-connections/*" >/dev/null; then
  mkdir -p /mnt/etc/NetworkManager/system-connections
  cp -a /etc/NetworkManager/system-connections/. /mnt/etc/NetworkManager/system-connections/
fi
# Keep any workspaces made in the live session.
if [ -d /home/thin/.config/thinbook ]; then
  mkdir -p /mnt/home/thin/.config
  cp -a /home/thin/.config/thinbook /mnt/home/thin/.config/
  chown -R 1000:100 /mnt/home/thin
fi
# Source of this build, used by Settings → Update.
if [ -n "$src" ] && [ -d "$src" ]; then
  mkdir -p /mnt/etc/thinbook
  cp -r "$src" /mnt/etc/thinbook/src
  chmod -R u+w /mnt/etc/thinbook/src
fi

sync
umount -R /mnt
cryptsetup close root || true
cryptsetup close swap || true
unset pw1 pw2

say ""
say "  ${green}${bold}ThinBook is installed.${reset}"
say ""
say "  1. Remove the USB stick."
say "  2. Press Enter to restart."
say "  3. Type your password when the Mac starts."
say ""
read -r _
systemctl reboot
