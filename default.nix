# pile as a release published it, for a project that uses this repository's
# source without its flake: `pkgs.callPackage pile { }`, with the source
# from npins, niv, tack or fetchTarball. It is built with that project's
# nixpkgs, or with the one pinned here when none is given.
{
  pkgs ? (import ./.tack { }).nixpkgs.legacyPackages.${builtins.currentSystem},
}:
pkgs.callPackage ./nix/release.nix { }
