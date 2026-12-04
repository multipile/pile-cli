+++
role = reference
summary = a pile declared in the tree or centrally, and moving between them
see = piles reshaping declarations diagrams doctor
+++
A git repository declares each pile in one of two layouts, and may mix
them. In the tree, a pile's declarations are in a `.pile/` in its
directory. Centrally, they are in a folder of `.pile/piles/` at the top of
the repository, and the directory has no `.pile/` of its own.

## They are one pile model

Every pile has a path, the subtree it covers, and a home, the folder that
holds its declarations. Both layouts give the same pile: an id, a name, a
path, an intent, and the same `.toml` files and diagrams in its home.
Only where the home is, and how the name and the path are written, differ:

- in the tree, the home is `<dir>/.pile/`, the path is `<dir>`, and the
  config's `name` line is the name (`pile guide piles`);
- centrally, the home is `.pile/piles/<name>/`, the name is the home's
  folder, and the config's `in-repo-path` line is the path.

So which pile a path is in, which pile holds which, and every link, query
and diagram read the same either way. `pile list`, `pile show` and
`pile doctor` say a central pile's home.

## Declare a pile centrally

Run `pile init --central --set name=<name>` in the directory. It writes
`.pile/piles/<name>/config` and `intent.md`, and the config has no `name`:

```
kind = gitpile
version = 1
id = 9f8e7d6c5b4a39281706f5e4d3c2b1a0
in-repo-path = services/billing
```

- `in-repo-path` is the directory, from the top, written without `:/`. It
  is never empty, never begins with `/` or `:/`, never climbs with `..`,
  never points into a `.pile/`, and never names a file. `pile set
  in-repo-path` changes it, and says when git sees no file there yet.
- A name is one pile's, across both layouts.
- `.pile/piles/` is kept for central homes: a file directly in it is an
  `unread-file` in no pile. The top's `.pile/` may hold it and nothing
  else, and is then not a pile.
- Its declarations are in the top's directory, so `pile files` lists them
  under the top pile, and `pile log` and `pile status` count them as the
  central pile's own.

## Choose a layout

In the tree, a pile moves with its directory: `git mv` takes its `.pile/`
along. Centrally, the directories hold no `.pile/`, and every pile is declared
in one place, at a price: after a `git mv` of the directory the config names
the old path, and doctor reports `path-moved` until `in-repo-path` names the
new one. Choose the tree unless the team wants no `.pile/` in its directories.

## What doctor reports

These are problems, and `pile doctor --help` lists them:

- `path-claimed-twice`: a directory declared in both layouts, or by two
  central homes. Every other command refuses until one is removed.
- `key-not-in-layout`: `in-repo-path` in the tree, or `name` centrally.
- `path-invalid`: an `in-repo-path` that is missing or is no path.
- `invalid-name`: a central home's folder that is not a name.
- `path-moved`: git saw the directory move. Run the `pile set` it prints.
- `path-gone`: git sees no file there: removed, split, ignored, or moved
  with `mv` and not staged, which `git add` turns into `path-moved`.

## Move a pile from one layout to the other

Its id stays, so it is the same pile, and every link still names it. Make
the move one commit, with `pile doctor` exiting 0 before it.

From the tree to central, for the pile at `services/billing`:

```sh
pile set name billing :/services/billing   # when it has no name
mkdir -p .pile/piles
git mv services/billing/.pile .pile/piles/billing
```

Then, in `.pile/piles/billing/config`, replace the `name` line with
`in-repo-path = services/billing`, and run `pile doctor`.

From central to the tree:

```sh
git mv .pile/piles/billing services/billing/.pile
```

Then, in `services/billing/.pile/config`, replace the `in-repo-path` line
with `name = billing`, and run `pile doctor`. Until a config is edited,
doctor names the key out of place, and the fix. Then it exits 0, with
two notes until the move is committed: `unmade` for the home the pile
left, and `not-committed` for the one it is in now.

## Rename a central pile

Its name is its home's folder, so `pile set name` refuses with
`not-in-layout`, and prints the move: `git mv .pile/piles/billing
.pile/piles/payments`. Rewrite every `"@billing"` and `@billing` in the
same commit, as for any rename (`pile guide reshaping`).
