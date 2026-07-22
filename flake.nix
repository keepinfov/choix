{
  description = "choix - configurable GTK4/libadwaita chooser that asks a question and runs the chosen command";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
  };

  outputs = { self, nixpkgs, flake-utils }:
    flake-utils.lib.eachDefaultSystem (system:
      let
        pkgs = import nixpkgs { inherit system; };
        choix = pkgs.rustPlatform.buildRustPackage {
          pname = "choix";
          version = "0.1.0";
          src = ./.;
          cargoLock.lockFile = ./Cargo.lock;
          nativeBuildInputs = with pkgs; [ pkg-config wrapGAppsHook4 ];
          buildInputs = with pkgs; [ gtk4 libadwaita glib ];
          postInstall = ''
            install -Dm444 data/dev.keepinfov.choix.svg \
              $out/share/icons/hicolor/scalable/apps/dev.keepinfov.choix.svg
            install -Dm444 data/dev.keepinfov.choix-symbolic.svg \
              $out/share/icons/hicolor/symbolic/apps/dev.keepinfov.choix-symbolic.svg
            install -Dm444 data/dev.keepinfov.choix.desktop \
              $out/share/applications/dev.keepinfov.choix.desktop
          '';
        };
      in {
        packages.default = choix;
        packages.choix = choix;
        apps.default = { type = "app"; program = "${choix}/bin/choix"; };
        devShells.default = pkgs.mkShell {
          nativeBuildInputs = with pkgs; [ pkg-config wrapGAppsHook4 ];
          buildInputs = with pkgs; [ gtk4 libadwaita glib cargo rustc rust-analyzer clippy ];
        };
      })
    // {
      nixosModules.default = import ./nix/module.nix self;
    };
}
