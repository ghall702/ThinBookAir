# The USB stick: boots straight into ThinBook so you can try it, and can install itself.
{
  self,
  lib,
  modulesPath,
  ...
}:
let
  installed = self.nixosConfigurations.thinbook.config.system.build.toplevel;
in
{
  imports = [ "${modulesPath}/installer/cd-dvd/iso-image.nix" ];

  image.baseName = lib.mkForce "thinbook-live";
  isoImage = {
    volumeID = "THINBOOK";
    makeEfiBootable = true;
    makeUsbBootable = true;
    squashfsCompression = "xz -Xdict-size 100% -Xbcj x86"; # keeps the image under GitHub's 2 GB file limit
    # Ship the installed system inside the stick so installing needs no download or compiling.
    storeContents = [ installed ];
    appendToMenuLabel = " — ThinBook live";
  };

  environment.etc."thinbook-live".text = "";
  environment.etc."thinbook/install-system".text = "${installed}";
  environment.etc."thinbook/install-source".text = "${self}";
  environment.etc."thinbook/update-source".text =
    "https://github.com/ghall702/ThinBookAir.git claude/upbeat-goldberg-24935x\n";

  # Live session: no password, nothing persistent.
  users.users.thin.initialHashedPassword = "";
  security.sudo.wheelNeedsPassword = lib.mkForce false;
  networking.hostName = lib.mkForce "thinbook-live";
}
