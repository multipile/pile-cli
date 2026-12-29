# pile as a release published it: the archive for this machine, fetched
# from GitHub and checked against the sha256 that release.json gives for it.
# scripts/nix-release writes that file after every release, so on main it
# names the newest one. At a tag it names the release before that tag's own.
#
# It needs nothing but nixpkgs. The flake's release package and overlay, and
# default.nix at the root, all call it.
{
  lib,
  stdenvNoCC,
  fetchurl,
}:
let
  release = lib.importJSON ./release.json;
  platforms = {
    x86_64-linux = "linux-amd64";
    aarch64-linux = "linux-arm64";
    x86_64-darwin = "darwin-amd64";
    aarch64-darwin = "darwin-arm64";
  };
  platform = platforms.${stdenvNoCC.hostPlatform.system};
in
stdenvNoCC.mkDerivation {
  pname = "pile";
  inherit (release) version;
  src = fetchurl {
    url = "https://github.com/multipile/pile-cli/releases/download/v${release.version}/pile-${release.version}-${platform}.tar.gz";
    sha256 = release.sha256.${platform};
  };
  # The archive holds one file, pile, and no directory.
  sourceRoot = ".";
  # The binary is used as it was released: Linux's links no libc, and
  # stripping macOS's would break its signature.
  dontBuild = true;
  dontFixup = true;
  installPhase = ''
    install -Dm755 pile $out/bin/pile
  '';
  meta = {
    description = "pile, the command-line tool of multipile";
    homepage = "https://multipile.dev";
    license = lib.licenses.mit;
    mainProgram = "pile";
    platforms = lib.attrNames platforms;
  };
}
