## Piles (2026-11-07)

This repository uses piles to organize itself, with their metadata in
`.pile/` directories. Work in it with the `pile` command, from
https://multipile.dev.
- Start every session with `pile guide`: it says how to read the repository
  by pile, and lists the workflows to carry out.
- `pile doctor` must exit 0 before a commit.

## Working in this repository

This repository builds `pile`, the binary of multipile.

### Before a commit

`pile guide commit-a-change` says what holds before any commit. Here, also:

- Run the whole check: `nix develop -c scripts/check`. It must pass. It holds
  the two pins of multipile's diagrams to one commit, builds `bin/pile`,
  checks the formatting, runs clippy, every test and every
  journey, builds every platform a release is built for, and runs
  `pile doctor` on this repository's piles.
- `pile doctor` must exit 0. Run it on its own while you work: it says
  what is wrong with any pile, and how to fix it.
- `pile` makes no commit. Commit with `git commit`. Do not push or tag.
- What reaches `main` is not released by itself. CI builds it and keeps one
  pull request open, "Release <version>": merging that one tags and
  publishes it. It is closed while the newest commit on `main` is not built,
  or fails its checks. Do not merge it, or change `nix/release.json`, unless asked
  to release.

### The toolchain

Every script here runs with the tools `flake.nix` pins, in its shell:
enter it with `nix develop`, or put `nix develop -c` in front. The shell
puts `bin/` first on PATH, and `bin/pile` is what `scripts/build` last
wrote. Git does not track it, so it can be stale.

A dependency the code needs is a Cargo dependency. One that is not on
crates.io is a `git` dependency pinned to a commit with `rev`. A tool a
script needs is added to the shell's `packages` in `flake.nix`.

What `flake.nix` is built from is pinned with tack, which the shell
brings: `.tack/pins.toml` says where each pin comes from, and
`.tack/pins.lock.json` locks it. `tack add` adds a pin, `tack look` says
how far each is behind, and `tack update <pin>` moves one. A plain
`tack update` moves every pin it can. Commit `.tack/` with the change
that needs it.

multipile's diagrams are pinned in two places, to one commit:
`crates/diagrams/Cargo.toml` pins their top crate, `diagram-pipeline`, with `rev`,
and `.tack/pins.toml` pins `diagrams`, whose cases the tests run, with
`?rev=` in its `url`. Move both together, and commit `Cargo.lock` and
`.tack/pins.lock.json` with them. `scripts/pins`, which the check runs
first, fails when they differ.

```sh
# write the commit as the rev of diagram-pipeline, and as the rev in the
# url of diagrams in .tack/pins.toml, then
cargo update -p diagram-pipeline
tack update diagrams
```

### What a session learns

This repository is self-contained. What a session learns about it, and
anybody working on it needs, is written here, or on the page or in the
README it is about, and not only in an agent's own memory.

Only what is true on every machine is written here. What comes from how one
machine is set up, such as a tool installed there that gets in the way,
stays out: keep it in that machine's own notes, or change the repository so
that it no longer matters.

### The playground

`playground/` tries `pile guide adopt` on copies of real projects: one agent
brings the piles, and another answers as the project's owner. Any number run
at once. When somebody asks to try an adopt, or a page the adopt workflow
prints has changed, carry out `playground/README.md`: this session starts
the agents. Runs stay in `playground/runs/`, which git ignores. When a run
shows something to fix, fix the page, and say what the run showed in the
commit.

### The piles

This repository declares its own piles, and each has a `.pile/config` and an
`intent.md`, and nothing else. Read them with the binary built here:
`pile list`, `pile show`, `pile which`, `pile files`, `pile status` and
`pile log`, and check them with `pile doctor`. `pile guide reading` says
which to reach for. Declare a new pile by
running `pile init` in its directory, and name it with `pile set name`.

- Each crate is a folder under `crates/`. So far, each crate is also a pile.
- An intent takes the shape the intents here already take: it starts with
  its headline, what the pile is, then says what belongs in it and what
  does not, and ends with the closing pair "Read this pile to find out…
  Change it when…".
- Read a pile's intent before you change it, and keep the intent true in the
  same commit.
- The skills that send an agent to `pile` live in the plugin repository,
  [multipile/multipile-agent-plugins](https://github.com/multipile/multipile-agent-plugins),
  in `plugins/gitrepo/skills`, and not here. They hold no workflow and no
  reference page of their own: each says when it applies, and names the
  `pile guide` page to print and the commands to run. Nothing checks them
  against the binary. So a page that is renamed or removed, or a command
  a skill names that changes, changes the skill too, in a commit there
  that goes with the one here.

### Tests

Every command has at least one test in `crates/pile/tests/suite` that drives
the built binary against a real git repository. A command's tests come in
the same commit as the command.

A change to what a user of `pile` sees also comes with a new or changed
journey in `journeys/stories/`, in the same commit. A journey is a whole
session told as a bash script, and the check runs every one. Run them with
`nix develop -c journeys/run`, watch one with `SHOW=1`, and record one with
`nix develop -c journeys/record <journey>`. `journeys/README.md` says how to
write one.

The tests of `crates/diagrams` run every case of multipile's diagrams: each
diagram that must read and draw, each file that must be refused, and each
pair to compare. The flake builds the cases at the pinned commit and says
where they are in `DIAGRAM_CASES`, in its shell and in its own checks. So
run the tests in the shell, with `nix develop -c cargo test`: outside it
those tests fail, and say so.

The guide's pages describe the commands. A change to a command is done
only once every page that names it has been read again, and changed where
it is no longer true. The tests check that each command a page names
exists. They cannot check what a page says of it.
