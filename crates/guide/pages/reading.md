+++
role = reference
summary = which command reads what, and when to reach for each
see = paths links doctor query properties start-a-change read-a-change
+++
These commands read the repository by pile. None of them writes, and none
judges: `pile doctor` is the one with a verdict. Each command's help says
what it prints. This page says when to reach for which.

```sh
pile list                   # every pile: its name, its path, its id, its links
pile list --tree            # each pile under the pile it is mounted in
pile show <pile>            # one pile whole: config, children, links, intent
pile which <path>           # the pile a path is in, its headline and links
pile files <pile>           # one pile's own files, and how long each is
pile status                 # what changed since the last commit, by pile
pile status --all --brief   # a line per pile, for the whole repository
pile gitdiff <a>...<b>      # what b changed since it left a, by pile
pile impact <a>...<b>       # that change's blast radius, on each measure
pile log <pile>             # the commits that changed one pile
pile query '<program>'      # a question of your own, asked of what is declared
pile doctor                 # what is wrong with any pile
```

## Start wide, then narrow

`pile list` is the cheapest way to see what the repository declares, and
`pile list --tree` shows how the piles nest. Then `pile which` finds the
pile a file is in. Piles nest, so the path alone does not show which pile
that is, and `which` answers for a file that does not exist yet as readily
as for one that does. Then `pile show` prints that pile whole, its intent
with it. Read it before you change the pile.

## Follow a pile's links

A link says what a pile is to another node, and a change at one end of it
may be owed at the other. `pile show` prints each link the pile is at one
end of, with the node at the other end. When that node is a pile, read it
too with `pile show`, before you change what the link says one end relies
on (`pile guide links`).

## Ask what no command prints

`pile query` answers a question the other commands do not: which piles
rely on this one through another, which carry a label, which no link
reaches. The question is a short Datalog program, read against every
node, link and type the repository declares (`pile guide query`).

## See what reading costs

`pile files` says what reading a pile will cost, in lines and bytes,
before you read it. It lists the pile's own files, without its children's,
which `git ls-files` of the directory cannot give.

## `--all` is what widens `status`

`pile status` reports the pile you are in and the piles under it.
`--all` reports every pile, from anywhere. `--brief` prints a line per
pile, and does not widen what is reported. So inside a child pile,
`pile status --brief` says nothing of the rest of the repository.

A change that crossed a boundary shows in both piles, so read status with
`--all` even when you changed one pile. `git diff` is still how you read
the lines that changed.

## `gitdiff` is git diff, read by pile

`pile status` is what changed since the last commit. `pile gitdiff` is
what changed between any two revisions, named as `git diff` names them:
one revision against the working copy, two spaced or as `a..b`, or
`a...b`, from where b left a. A branch read as a pull request into main
is `pile gitdiff main...HEAD`. Each changed pile comes with its intent's
headline, and says when the change rewrote its intent.

`pile impact` names its revisions the same way, and answers for the same change.
On each measure the repository declares, it gives the change's blast radius: the
highest level among the piles the change touched (`pile guide properties`). A
change cannot lower its own: a pile whose level it rewrote counts at the higher
of the two, and a pile it removed at the level it had. A measure the change
broke or removed is answered as the first side declares it, and its block says
so. It judges nothing, and exits 0 whatever the levels are. A refusal, such as a
revision that names nothing, or no repository, exits as `gitdiff`'s does.

## `log` is a pile's own history

`git log` of a directory is the history of every pile under it too.
`pile log` is the pile's own: the commits that changed its own files, and
what else each one changed. Its last lines count the piles it changed
together with, and who made the commits. Who made them is who to ask about
the pile.

## When a command refuses

Every refusal says what fixes it, in `next` or on the lines under it. A
config that cannot be read makes every command refuse but `pile doctor`.
So when a command refuses over the repository, run `pile doctor` to find
out why.
