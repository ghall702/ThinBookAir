# The system installed on the MacBook's internal SSD (by thinbook-install).
{ lib, ... }:
{
  boot.loader.systemd-boot = {
    enable = true;
    configurationLimit = 5;
    editor = false;
  };
  # The Mac boots EFI/BOOT/BOOTX64.EFI by itself; don't touch Apple's NVRAM.
  boot.loader.efi.canTouchEfiVariables = false;
  # Hold Space while starting to pick an older version (rollback) — otherwise boot straight in.
  boot.loader.timeout = 0;

  boot.initrd.systemd.enable = true;
  boot.initrd.availableKernelModules = [
    "nvme"
    "xhci_pci"
    "usbhid"
    "usb_storage"
    "sd_mod"
  ];
  # t2bce must be in the initrd so the internal keyboard works at the password prompt.
  boot.initrd.kernelModules = [
    "t2bce_dma"
    "t2bce_core"
    "t2bce_vhci"
  ];
  boot.plymouth.enable = true;
  boot.kernelParams = [ "splash" ];

  boot.initrd.luks.devices = {
    root = {
      device = "/dev/disk/by-partlabel/thinbook-root";
      allowDiscards = true;
    };
    swap = {
      device = "/dev/disk/by-partlabel/thinbook-swap";
      allowDiscards = true;
    };
  };
  fileSystems."/" = {
    device = "/dev/mapper/root";
    fsType = "ext4";
    options = [ "noatime" ];
  };
  fileSystems."/boot" = {
    device = "/dev/disk/by-partlabel/thinbook-efi";
    fsType = "vfat";
    options = [
      "fmask=0077"
      "dmask=0077"
    ];
  };
  swapDevices = [ { device = "/dev/mapper/swap"; } ];
  boot.resumeDevice = "/dev/mapper/swap";
  services.fstrim.enable = true;

  environment.etc."thinbook/update-source".text =
    "https://github.com/ghall702/ThinBookAir.git claude/upbeat-goldberg-24935x\n";
}
