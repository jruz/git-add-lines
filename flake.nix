{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs = { nixpkgs, rust-overlay, ... }:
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
    in
    {
      devShells = forAllSystems ({ pkgs }: {
        default = pkgs.mkShell {
          packages = with pkgs; [
            (rust-bin.fromRustupToolchainFile ./rust-toolchain.toml)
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
            echo "  git-lines Development Shell"
            echo "  ───────────────────────────"
            echo "  rustc $(rustc --version | cut -d' ' -f2)"
            echo "  cargo $(cargo --version | cut -d' ' -f2)"
            echo "  just ${pkgs.just.version}"
            echo "  taplo ${pkgs.taplo.version}"
            echo "  nushell ${pkgs.nushell.version}"
            echo ""
          '';
        };
      });
    };
}
