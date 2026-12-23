# The adopt playground

A trial is one agent bringing piles to a copy of a project that has none,
by `pile guide adopt`, while another agent answers as the project's owner.
Any number run at once: each has a copy of the project, a copy of `pile`,
and a directory for what the two agents say to each other. They are kept in
`playground/runs/`, and the projects they are copied from in
`playground/cache/`. Git ignores both, so `git clean -x` removes them.

## Run a trial

```sh
nix develop -c scripts/build
playground/run new young-shop --owner careful      # prints the run's name
playground/run new changesets --owner skeptic --count 3
```

Then, in a Claude Code session in this repository, say which runs to carry
out. For each, the session:

1. starts an agent with what `playground/run prompt <run> adopter` prints;
2. when it ends its turn with WAITING, starts an agent with what
   `playground/run prompt <run> owner` prints, or resumes the one it has;
3. resumes the adopter, and goes on until it says DONE.

Paste the prompt, and do not have the agent run the command: this directory
holds what a good answer is. To play the owner yourself, write
`talk/<n>-owner.md` in place of step 2.

## See what came of it

```sh
playground/run list
playground/run check <run>          # exits 1, and says why, when it is broken
playground/run compare <run> <run>  # a table, a column a run
playground/run rm <run>
```

`check` says only whether a result holds up: doctor passes, the group is
small, links come with a map that draws, and nothing else was changed. No
link is not an error, since an owner may refuse them: `compare` shows it.
Whether the piles are the ones that matter, and each sentence is true, is
yours to say.
`compare` does not name the guide each run had, so judge first, then ask
`list`. An owner who said no leaves nothing to check: read `talk/`.

Agents vary, so one run of each guide shows what to fix, and not which
guide is better. For that, make three or more of each, and trust only a
large difference.

## What there is to choose from

- `projects/<name>/`: a `source`, the repository and the whole id of the
  commit to copy, or a
  `make` that writes one; `brief.md`, what its owner knows; and `judge.md`,
  what a good run finds, where that is known.
- `owners/<name>.md`: how an owner behaves, whatever the project.
  `agreeable` corrects nothing, `busy` skims, `careful` checks each
  sentence, and `skeptic` has to be won over.

## What it does not do

A run is kept apart by its own files, and not by a sandbox: its agents have
the permissions of the session that starts them. Use projects you would
let that session read.
