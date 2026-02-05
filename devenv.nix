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
    channel = "stable";
    version = "1.93.0";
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
