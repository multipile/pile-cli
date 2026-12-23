+++
role = reference
summary = the files that link the first piles and draw them, to copy
see = adopt types aux links diagrams diagram-includes refine
+++
Three kinds of file link a repository's first piles and draw them. Copy
each, and change only the names and the words.

## The link type, once

`.pile/types.toml`, at the top. A link is of a type, and this one is
enough to start with (`pile guide types`). A pile may hold it when its
config says `kind = auxiliary-gitpile`, as the top pile's does when it was
declared with that kind (`pile guide aux`):

```toml
version = "gitpile/1"

[[edge-types]]
name = "relies-on"
title = "one pile relies on what another is for"
source = ["pile"]
target = ["pile"]
do = "say what the source relies on, in words of the target's intent"
dont = "name a file or a path"
```

## The links, in the pile that relies

`.pile/piles/<name>/links.toml`, or `<dir>/.pile/links.toml` for a pile
declared in the tree, with one `[[edges]]` table for each link
(`pile guide links`):

```toml
version = "gitpile/1"

[[edges]]
type = "relies-on"
target = "@billing"
title = "charges customers through"
```

## The map, at the top

`.pile/diagrams/map.diagram`, with a box for each pile of the group and a
line for each link. `pile list --full` prints the ids.

```kdl
diagram architecture version=1 {
  title "How the shop fits together"
  desc "The web pages charge through billing, which records in the ledger."
  flow down
  box web     pile:id="<id>" sub="what a customer sees"
  box billing pile:id="<id>" sub="charges once a month" focal=#true
  box ledger  pile:id="<id>" sub="every charge"
  tier web
  tier billing
  tier ledger
  line web billing    label="charges via" pile:edge="relies-on"
  line billing ledger label="records in" pile:edge="relies-on"
}
```

- `desc` is the sentence the person agreed to in the proposal, word for
  word. Hold it to the code as you do an intent. The title, each `sub` and
  each `label` only shorten what was agreed, and claim nothing more.
- A box's name is the pile's name. `sub` is at most 32 characters, and
  says what the pile is for.
- `focal=#true` goes on the one pile a newcomer should read first.
- Each `tier` is a row, from what relies to what is relied on. Two piles
  that belong side by side share one: `tier web admin`. A line may run
  back up, where two piles rely on each other.
- A `label` is at most 14 characters, the link's title made short. A line
  may have none. Keep them to a word or two where lines meet at one box:
  doctor does not see one label cover another.
- Leave out the top pile: it holds the map, and is not what it is about.

`pile doctor --diagrams` checks it. The map shows what was chosen, so it
has no `include`: with one, doctor reports each link added later until the
map draws it. `pile guide diagram-includes` is for when you want that.
