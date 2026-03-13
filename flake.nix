{
  description = "git-add-lines: stage specific lines from git diffs";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs = { self, nixpkgs, rust-overlay, ... }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "x86_64-darwin"
        "aarch64-darwin"
      ];
      forAllSystems = f: nixpkgs.lib.genAttrs systems (system: f {
        pkgs = import nixpkgs {
          inherit system;
          overlays = [ rust-overlay.overlays.default ];
        };
      });
      cargoToml = builtins.fromTOML (builtins.readFile ./Cargo.toml);
      revision = self.rev or "dirty";
    in
    {
      packages = forAllSystems ({ pkgs }: {
        default = pkgs.rustPlatform.buildRustPackage {
          pname = cargoToml.package.name;
          version = cargoToml.package.version;
          src = ./.;
          cargoLock.lockFile = ./Cargo.lock;
          REVISION = revision;
          doCheck = false;
          buildInputs = pkgs.lib.optionals pkgs.stdenv.isDarwin [ pkgs.libiconv ];
        };
      });

      devShells = forAllSystems ({ pkgs }: {
        default = pkgs.mkShell {
          packages = with pkgs; [
            (rust-bin.fromRustupToolchainFile ./rust-toolchain.toml)
            bun
            cargo-nextest
            cargo-outdated
            cargo-watch
            fd
            just
            libiconv
            nushell
            ripgrep
            taplo
            woodpecker-cli
          ];

          shellHook = ''
            echo ""
            echo "  git-add-lines Development Shell"
            echo "  ───────────────────────────"
            echo "  rustc $(rustc --version | cut -d' ' -f2)"
            echo "  just ${pkgs.just.version}"
            echo "  bun ${pkgs.bun.version}"
            echo "  nushell ${pkgs.nushell.version}"
            echo ""
          '';
        };
      });
    };
}
