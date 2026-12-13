{
  description = "semis — CLI d'un corpus d'idées, specs et tickets";

  inputs.nixpkgs.url = "github:nixos/nixpkgs/nixos-unstable";

  outputs =
    { self, nixpkgs }:
    let
      systems = [
        "aarch64-darwin"
        "x86_64-linux"
        "aarch64-linux"
      ];
      forAll = f: nixpkgs.lib.genAttrs systems (system: f system nixpkgs.legacyPackages.${system});
    in
    {
      packages = forAll (
        _system: pkgs:
        let
          semis = pkgs.rustPlatform.buildRustPackage {
            pname = "semis";
            version = "0.1.0";
            src = self;
            cargoLock.lockFile = ./Cargo.lock;
            nativeCheckInputs = with pkgs; [
              git
              jujutsu
            ];
          };
        in
        {
          inherit semis;
          default = semis;
        }
      );

      # `nix flake check` ne construit que `checks` : sans cette ligne, les
      # `cargo test` ne partiraient qu'à la construction du paquet.
      checks = forAll (
        system: _pkgs: {
          default = self.packages.${system}.semis;
        }
      );

      devShells = forAll (
        _system: pkgs: {
          default = pkgs.mkShell {
            packages = with pkgs; [
              cargo
              clippy
              git
              jujutsu
              nixfmt
              rust-analyzer
              rustc
            ];
          };
        }
      );

      formatter = forAll (_system: pkgs: pkgs.nixfmt);
    };
}
