The central layout: a pile's declarations in a folder of `/.pile/piles/`
named as the pile is, whose config says the folder it covers in
`in-repo-path`.

What belongs here is everything this layout says through the layout trait:
that `/.pile/piles/` is reserved for it, so no other layout reads anything
there; that a home's folder names its pile, and is renamed with `git mv`;
what an `in-repo-path` may say, and how `pile set` moves a pile with it;
how `pile init --central` writes a new home; the refusals of a key it does
not keep; and what is wrong with a home of it, a folder that is not a
name, an `in-repo-path` that is no path, a path with no file under it, and
a home git ignores, which another name may keep from being ignored.
How git's history of moves says where that folder went belongs here too,
since only a central pile's folder moves away from its home. Its tests
read it on its own, and read it beside the in-tree layout only where the
two meet: the folder it reserves in the top's `.pile/`, a path a home of
each declares, and a key of one in a config of the other. What history
says of a home in any git layout does not belong here, and is asked of
what every git layout shares, and neither does what puts every layout's
homes and findings together. Nothing here writes.

Read this pile to find out where a central pile's declarations are, which
path they cover, and what doctor says when that path is gone. Change it
when where a central home is, what its config keeps, or how a gone path is
followed or told changes.
