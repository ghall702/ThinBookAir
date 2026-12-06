{
  lib,
  rustPlatform,
  pkg-config,
  wrapGAppsHook4,
  gtk4,
  libadwaita,
  librsvg,
}:

rustPlatform.buildRustPackage {
  pname = "thinbook-launcher";
  version = "0.1.0";
  src = lib.cleanSource ../../launcher;
  cargoLock.lockFile = ../../launcher/Cargo.lock;

  nativeBuildInputs = [
    pkg-config
    wrapGAppsHook4
    librsvg
  ];
  buildInputs = [
    gtk4
    libadwaita
  ];

  # Outlook-style background pictures: full size for the home screen, small round thumbs for Settings.
  postInstall = ''
    bg=$out/share/thinbook/backgrounds
    mkdir -p $bg
    for f in backgrounds/*.svg; do
      k=$(basename "$f" .svg)
      rsvg-convert -w 1920 -h 1200 "$f" -o "$bg/$k.png"
      rsvg-convert -w 192 -h 120 "$f" -o "$bg/$k-thumb.png"
    done
  '';

  meta = {
    description = "Workspace launcher and settings for the ThinBook Air cloud laptop";
    license = lib.licenses.mit;
    mainProgram = "thinbook-launcher";
    platforms = lib.platforms.linux;
  };
}
