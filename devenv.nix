{ pkgs, ... }:

{
  packages = with pkgs; [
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

  languages.rust = {
    enable = true;
    toolchainFile = ./rust-toolchain.toml;
  };

  git-hooks.hooks.check = {
    enable = true;
    entry = "just check";
    language = "system";
    pass_filenames = false;
  };

  enterShell = ''
    echo ""
    echo "  git-lines Development Shell"
    echo "  ───────────────────────────"
    rustc --version
    cargo --version
    echo ""
  '';
}
