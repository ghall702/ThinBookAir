{
  lib,
  rustPlatform,
  pkg-config,
  wrapGAppsHook4,
  gtk4,
  libadwaita,
}:

rustPlatform.buildRustPackage {
  pname = "thinbook-launcher";
  version = "0.1.0";
  src = lib.cleanSource ../../launcher;
  cargoLock.lockFile = ../../launcher/Cargo.lock;

  nativeBuildInputs = [
    pkg-config
    wrapGAppsHook4
  ];
  buildInputs = [
    gtk4
    libadwaita
  ];

  meta = {
    description = "Workspace launcher and settings for the ThinBook Air cloud laptop";
    license = lib.licenses.mit;
    mainProgram = "thinbook-launcher";
    platforms = lib.platforms.linux;
  };
}
