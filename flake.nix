{
  description = "pile, the binary of multipile: the toolchain it is built, checked and released with";

  # Every tool a script here runs comes from these inputs, pinned by
  # flake.lock. Rust is an exact version, never latest. The rest are the
  # versions nixpkgs holds at the pinned commit, and zig is named by its
  # version, because nixpkgs' default zig moves.
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    crane.url = "github:ipetkov/crane";
    # multipile's diagrams, for their cases as data: the diagrams they
    # promise something about, which the tests of crates/diagrams run. Only
    # that output is used, never their code, which is a Cargo dependency.
    # flake.lock pins this to the commit crates/diagrams/Cargo.toml pins the
    # crates to, and scripts/pins fails when the two differ.
    diagrams = {
      url = "github:multipile/diagrams";
      inputs.nixpkgs.follows = "nixpkgs";
      inputs.rust-overlay.follows = "rust-overlay";
      inputs.crane.follows = "crane";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      rust-overlay,
      crane,
      diagrams,
    }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "x86_64-darwin"
        "aarch64-darwin"
      ];
      forAll =
        f:
        nixpkgs.lib.genAttrs systems (
          system:
          let
            pkgs = import nixpkgs {
              inherit system;
              overlays = [ rust-overlay.overlays.default ];
            };
            # The targets are every platform a release is built for
            # (scripts/cross). Linux is built on musl, so the binary links no
            # libc.
            toolchain = pkgs.rust-bin.stable."1.99.1".default.override {
              extensions = [
                "clippy"
                "rustfmt"
              ];
              targets = [
                "aarch64-unknown-linux-musl"
                "x86_64-unknown-linux-musl"
                "aarch64-apple-darwin"
                "x86_64-apple-darwin"
              ];
            };
            zig = pkgs.zig_0_16;
            # nixpkgs wraps cargo-zigbuild with its own zig. This is the same
            # zig as the shell's, so every link uses one zig.
            cargo-zigbuild = pkgs.cargo-zigbuild.override { inherit zig; };
            craneLib = (crane.mkLib pkgs).overrideToolchain toolchain;
            src = pkgs.lib.cleanSourceWith {
              src = ./.;
              # More than Cargo's own files: the guide's pages are Markdown,
              # which the crates read when they are built, and the tests
              # read their fixtures, piles among them.
              filter =
                path: type:
                (craneLib.filterCargoSources path type)
                || pkgs.lib.hasSuffix ".md" path
                || pkgs.lib.hasInfix "/tests/fixtures" path
                || pkgs.lib.hasInfix "/.pile" path;
            };
            common = {
              inherit src;
              strictDeps = true;
              pname = "pile";
              # The tests drive the built binary against real git
              # repositories.
              nativeCheckInputs = [ pkgs.git ];
            };
            cargoArtifacts = craneLib.buildDepsOnly common;
            # The cases of multipile's diagrams: a directory of diagram files
            # and cases.json, which lists them. The tests are told where it
            # is in DIAGRAM_CASES, here in checks.test and in the shell.
            diagramCases = diagrams.packages.${system}.cases;
          in
          f {
            inherit
              pkgs
              toolchain
              zig
              cargo-zigbuild
              craneLib
              common
              cargoArtifacts
              diagramCases
              ;
          }
        );
    in
    {
      packages = forAll (
        {
          pkgs,
          craneLib,
          common,
          cargoArtifacts,
          ...
        }:
        {
          # pile, built for this machine from this commit. Its tests run in
          # checks.test, not here. A flake that pins this one at a tag gets
          # that tag's pile from it. A release is built by scripts/release,
          # not by this.
          default = craneLib.buildPackage (
            common
            // {
              inherit cargoArtifacts;
              cargoExtraArgs = "--locked -p pile";
              doCheck = false;
            }
          );

          # pile as a release published it: the archive for this machine,
          # fetched from GitHub and checked against the sha256 that
          # nix/release.json gives for it. scripts/nix-release writes that
          # file after every release, so on main it names the newest one, and
          # `nix profile install github:multipile/pile-cli#release` installs
          # it without building anything. At a tag it names the release
          # before that tag's own.
          release =
            let
              release = builtins.fromJSON (builtins.readFile ./nix/release.json);
              platform =
                {
                  x86_64-linux = "linux-amd64";
                  aarch64-linux = "linux-arm64";
                  x86_64-darwin = "darwin-amd64";
                  aarch64-darwin = "darwin-arm64";
                }
                .${pkgs.stdenv.hostPlatform.system};
            in
            pkgs.stdenvNoCC.mkDerivation {
              pname = "pile";
              inherit (release) version;
              src = pkgs.fetchurl {
                url = "https://github.com/multipile/pile-cli/releases/download/v${release.version}/pile-${release.version}-${platform}.tar.gz";
                sha256 = release.sha256.${platform};
              };
              # The archive holds one file, pile, and no directory.
              sourceRoot = ".";
              # The binary is used as it was released: Linux's links no
              # libc, and stripping macOS's would break its signature.
              dontBuild = true;
              dontFixup = true;
              installPhase = ''
                install -Dm755 pile $out/bin/pile
              '';
              meta = {
                description = "pile, the command-line tool of multipile";
                homepage = "https://multipile.dev";
                license = pkgs.lib.licenses.mit;
                mainProgram = "pile";
                platforms = systems;
              };
            };
        }
      );

      # What `nix flake check` runs: the tests, clippy and rustfmt. crane
      # passes --locked to each. scripts/check runs these and more: the
      # journeys, the cross builds and doctor, which need the shell.
      checks = forAll (
        { craneLib, common, cargoArtifacts, diagramCases, ... }:
        {
          test = craneLib.cargoTest (
            common
            // {
              inherit cargoArtifacts;
              cargoTestExtraArgs = "--workspace";
              DIAGRAM_CASES = "${diagramCases}";
            }
          );
          clippy = craneLib.cargoClippy (
            common
            // {
              inherit cargoArtifacts;
              cargoClippyExtraArgs = "--workspace --all-targets -- --deny warnings";
            }
          );
          fmt = craneLib.cargoFmt { inherit (common) src pname; };
        }
      );

      # The shell every script here runs in: `nix develop`, or
      # `nix develop -c <script>`.
      devShells = forAll (
        {
          pkgs,
          toolchain,
          zig,
          cargo-zigbuild,
          diagramCases,
          ...
        }:
        {
          default = pkgs.mkShell {
            DIAGRAM_CASES = "${diagramCases}";
            packages = [
              toolchain
              zig
              cargo-zigbuild
              pkgs.jq
              pkgs.asciinema
              pkgs.git
              pkgs.curl
            ];
            # bin/ is first on PATH, so `pile` is what scripts/build last
            # wrote. On Linux, a build for this machine links with zig
            # (scripts/zig-cc), not with whatever cc the machine has.
            shellHook = ''
              root=$(git rev-parse --show-toplevel 2>/dev/null || pwd)
              export PATH="$root/bin:$PATH"
              export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="$root/scripts/zig-cc"
              export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER="$root/scripts/zig-cc"
            '';
          };
        }
      );

      formatter = forAll ({ pkgs, ... }: pkgs.nixfmt);
    };
}
