# FivePlay for Nix and NixOS, built from this repository:
#
#   nix run github:draftiermovie/fiveplay              # play
#   nix profile install github:draftiermovie/fiveplay  # keep it installed
#   nix develop                                        # work on the game
#
# (With flakes turned on; otherwise add
# --extra-experimental-features 'nix-command flakes'.)
{
  description = "FivePlay, a fast arena shooter against bots or other players online";

  inputs.nixpkgs.url = "https://channels.nixos.org/nixos-unstable/nixexprs.tar.xz";

  outputs =
    { self, nixpkgs }:
    let
      lib = nixpkgs.lib;
      eachSystem = f: lib.genAttrs [ "x86_64-linux" "aarch64-linux" ] (s: f nixpkgs.legacyPackages.${s});
      # Opened while the game runs, so the linker does not see them.
      runtimeLibs = pkgs: [
        pkgs.libx11
        pkgs.libxcursor
        pkgs.libxi
        pkgs.libxkbcommon
        pkgs.vulkan-loader
        pkgs.wayland
      ];
      buildLibs = pkgs: [
        pkgs.alsa-lib
        pkgs.udev
        pkgs.wayland
      ];
    in
    {
      packages = eachSystem (pkgs: rec {
        default = fiveplay;
        fiveplay = pkgs.rustPlatform.buildRustPackage {
          pname = "fiveplay";
          version = (lib.importTOML ./Cargo.toml).package.version;
          src = lib.fileset.toSource {
            root = ./.;
            fileset = lib.fileset.unions [
              ./Cargo.toml
              ./Cargo.lock
              ./build.rs
              ./assets
              ./src
              ./net
              ./server
              ./packaging
            ];
          };
          cargoLock.lockFile = ./Cargo.lock;
          # The tests run in .github/workflows/build.yml.
          doCheck = false;
          nativeBuildInputs = [
            pkgs.pkg-config
            pkgs.makeWrapper
          ];
          buildInputs = buildLibs pkgs;
          postInstall = ''
            install -Dm644 packaging/linux/fiveplay.desktop -t $out/share/applications
            install -Dm644 packaging/icon.png $out/share/icons/hicolor/512x512/apps/fiveplay.png
            wrapProgram $out/bin/fiveplay \
              --prefix LD_LIBRARY_PATH : ${lib.makeLibraryPath (runtimeLibs pkgs)}
          '';
          meta = {
            description = "Fast arena shooter against bots or other players online";
            homepage = "https://github.com/draftiermovie/fiveplay";
            mainProgram = "fiveplay";
            platforms = lib.platforms.linux;
          };
        };
      });

      devShells = eachSystem (pkgs: {
        default = pkgs.mkShell {
          nativeBuildInputs = [
            pkgs.cargo
            pkgs.clippy
            pkgs.pkg-config
            pkgs.rustc
            pkgs.rustfmt
          ];
          buildInputs = buildLibs pkgs;
          LD_LIBRARY_PATH = lib.makeLibraryPath (runtimeLibs pkgs);
        };
      });
    };
}
