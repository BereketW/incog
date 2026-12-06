# Build the package from this checkout: nix-build packaging/nix/test.nix
let
  pkgs = import (fetchTarball "https://github.com/NixOS/nixpkgs/archive/nixos-unstable.tar.gz") { };
  src = pkgs.lib.cleanSourceWith {
    src = ../..;
    filter = path: type: !(builtins.elem (baseNameOf path) [ "target" ".git" "site" ".impeccable" ".taste-skill" ]);
  };
in
pkgs.callPackage ./package.nix {
  inherit src;
  cargoLock.lockFile = ../../Cargo.lock;
}
