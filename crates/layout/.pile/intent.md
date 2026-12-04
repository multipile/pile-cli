Where a repository keeps its piles' declarations: the first stage of
reading a repository's piles, and the only one that asks the storage
interface anything.

What belongs here is each layout a repository can keep its piles in: in a
git repository, the in-tree `.pile/` in each directory a pile covers, and
the central `.pile/piles/<name>/` at the top, whose config's `in-repo-path`
says the directory, which is the one key of a config a layout reads. Which
home holds each declaration file belongs here, with the folders inside a
home it does not hold and the files no home holds, and how each layout says
which path a home covers and which pile it declares, with what is wrong
with how it says it: a key the layout does not take, a path or a name that
is none, a path no file is under, with where git saw its directory move,
and a path two homes declare. Locating a repository's piles belongs here,
from the storage to the homes the later stages are handed, and so do the
findings of doctor's survey that only a layout can make: what is wrong with
where a home is, the files in one, or in none, that nothing reads, and the
checks that need a revision, such as whether a clone would have a pile, a
pile is being unmade, or a central pile's directory was moved, since they
differ from layout to layout. What a config, an intent or a `.toml` file
says does not belong here, and neither do the checks of a pile on its own:
they are read from the files a home holds, the same in every layout, and
the report that puts them beside this pile's findings is the command
line's. Neither does what a command prints. Nothing here writes.

Read this pile to find out where a pile's declarations are kept, and what
doctor finds wrong with where they are. Change it when a layout is added or
changed, or when a check of where a home is, or of its history, is.
