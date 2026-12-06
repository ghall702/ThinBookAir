{
  description = "ThinBook Air: a lightweight cloud laptop OS for the 2018 Intel MacBook Air (Apple T2)";

  inputs = {
    # Pinned to the same nixpkgs and nixos-hardware revisions as the t2linux
    # project's own NixOS ISO (github:t2linux/nixos-t2-iso), so the T2 kernel
    # is already built in the t2linux binary caches instead of compiling on the Air.
    nixpkgs.url = "https://releases.nixos.org/nixos/unstable/nixos-26.11pre1017464.567a49d1913c/nixexprs.tar.xz";
    nixos-hardware.url = "git+https://github.com/NixOS/nixos-hardware?shallow=1&rev=875776f0252fcb8618bb948640a0d1f7a5b362be";
  };

  nixConfig = {
    extra-substituters = [
      "https://t2linux.cachix.org"
      "https://cache.soopy.moe"
    ];
    extra-trusted-public-keys = [
      "t2linux.cachix.org-1:P733c5Gt1qTcxsm+Bae0renWnT8OLs0u9+yfaK2Bejw="
      "cache.soopy.moe-1:0RZVsQeR+GOh0VQI9rvnHz55nVXkFardDqfm4+afjPo="
    ];
  };

  outputs =
    {
      self,
      nixpkgs,
      nixos-hardware,
    }:
    let
      system = "x86_64-linux";
      pkgs = import nixpkgs {
        inherit system;
        config.allowUnfree = true;
        overlays = [ self.overlays.default ];
      };
      mkSystem =
        extraModules:
        nixpkgs.lib.nixosSystem {
          inherit system;
          specialArgs = { inherit self nixos-hardware; };
          modules = [
            { nixpkgs.overlays = [ self.overlays.default ]; }
            ./nix/modules/thinbook.nix
          ] ++ extraModules;
        };
    in
    {
      overlays.default = final: prev: {
        thinbook-launcher = final.callPackage ./nix/pkgs/launcher.nix { };
        thinbook-scripts = final.callPackage ./nix/pkgs/scripts.nix { };
      };

      packages.${system} = {
        launcher = pkgs.thinbook-launcher;
        scripts = pkgs.thinbook-scripts;
        # Bootable USB image: runs the full ThinBook experience live, and can install itself.
        iso = self.nixosConfigurations.live.config.system.build.isoImage;
        default = self.packages.${system}.iso;
      };

      nixosConfigurations = {
        # The installed system on the MacBook's internal SSD.
        thinbook = mkSystem [ ./nix/hosts/installed.nix ];
        # The live/installer USB image.
        live = mkSystem [ ./nix/hosts/live.nix ];
      };

      devShells.${system}.default = pkgs.mkShell {
        inputsFrom = [ pkgs.thinbook-launcher ];
        packages = with pkgs; [
          cargo
          rustc
          clippy
          rustfmt
          sway
          grim
          foot
        ];
      };
    };
}
