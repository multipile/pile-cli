The words this repository's piles use to say what they are to one
another: the types their nodes and links are of.

What belongs here is each node type and edge type the piles declare, and
what each means, in `types.toml`. So far there are two. `layout` is a way
a repository keeps its piles' declarations, and its nodes are at home in
`@layout`, which reads each one. `feeds` says that one stage of reading a
repository's piles hands what it worked out to the next, so the links of
it draw the path from the storage to what a command prints; a link of it
is written in the home of the stage that hands over. The nodes and links
themselves do not belong here, and neither does anything a crate builds:
this pile holds no code.

Read this pile to find out what a node or a link between the piles here
means. Change it when the piles need a word they do not have, or a word
comes to mean something else.
