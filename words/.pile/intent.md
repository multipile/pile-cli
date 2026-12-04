The words this repository's piles use to say what they are to one
another: the types their nodes and links are of.

What belongs here is each node type and edge type the piles declare, and
what each means, in `types.toml`. So far there are two edge types.
`feeds` says that one stage of reading a repository's piles hands what it
worked out to the next, so its links draw the path from the storage to
what a command prints; a link of it is written in the home of the stage
that hands over. `plugs-into` says that a layout implements `@layout`'s
trait, and `@layout` asks it for the homes kept its way; a link of it is
written in the layout's home. A layout is a pile of its own, so it needs
no node type here. The nodes and links themselves do not belong here, and
neither does anything a crate builds: this pile holds no code.

Read this pile to find out what a link between the piles here means.
Change it when the piles need a word they do not have, or a word comes
to mean something else.
