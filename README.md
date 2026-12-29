# pile

`pile` is the command-line tool of multipile. multipile declares structure inside a git repository. A **pile** is a subtree with a `.pile/` directory that says what it is and why it is one thing.

> [!NOTE]
> **multipile is in early development.** Commands, file formats and output can still change between releases. Try it, and [tell us what you find](https://github.com/multipile/pile-cli/issues).

```sh
pile guide      # how to work in a repository of piles: start here
pile list       # every pile the repository declares
pile show       # one pile whole: its config, where it sits, its intent
pile status     # what changed since the last commit, by pile
pile gitdiff    # what changed between two revisions, by pile, as git diff names them
pile impact     # that change's blast radius: the highest level, on each measure, among the piles it touches
pile query      # a question of your own, asked of what the piles declare
pile doctor     # what every pile is, and what is wrong with any of them
pile diagram    # list the diagrams the piles keep, and draw one with what a change did to it
```

`pile --help` lists every command. `pile` makes no commit: git keeps the versions, the content and the history.

## Install

Releases are published on GitHub for macOS and Linux, on arm64 and amd64. With [Homebrew](https://brew.sh):

```sh
brew install multipile/tap/pile
```

With [mise](https://mise.jdx.dev):

```sh
mise use -g github:multipile/pile-cli
```

With [Nix](https://nixos.org), which installs the release's own binary, checked against the sha256 that `nix/release.json` gives for it:

```sh
nix profile install github:multipile/pile-cli#release
```

In a project, one pin of this repository covers every platform, and moving the pin moves `pile` to the newest release. Every way below but the first builds it with the project's own nixpkgs:

- **A flake**, with `inputs.pile.url = "github:multipile/pile-cli"`: use `pile.packages.${system}.release`.
- **A flake, with an overlay**: add `pile.overlays.default` to the overlays of your nixpkgs, and use `pkgs.pile`.
- **[tack](https://github.com/manic-systems/tack), npins, niv or `fetchTarball`**: use `pkgs.callPackage pile { }`, where `pile` is the pin.

Pin `main` for the newest release, or a tag for that one: from the first release after 0.2.15, each tag installs its own version.

Or download the archive for your platform from the [releases page](https://github.com/multipile/pile-cli/releases). Each one holds a single `pile` binary.

## Build

The toolchain is pinned in `flake.nix` and `.tack/`, so building needs [Nix](https://nixos.org) with flakes.

```sh
nix develop -c scripts/build    # writes bin/pile
nix develop -c scripts/check    # formatting, clippy, tests, journeys and every release platform
nix flake check                 # the tests, clippy and rustfmt, in the Nix sandbox
```

`AGENTS.md` describes how work is done in this repository.

## License

[MIT](LICENSE)
