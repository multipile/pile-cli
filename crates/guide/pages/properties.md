+++
role = reference
summary = declared properties: the values a key may take, which doctor checks
see = aux declarations types doctor query
+++
A property is a named value on a pile, a node or a link. Most are keys of their
own: any word, with any value, and nothing checks them (`pile guide
declarations`). A **declared property** is one an aux pile declares: what may
carry it, and the values it may take, each a word with what it means. `pile
doctor` then holds every key of that name to it.

Declare one when a misspelled value would mislead with nothing to say so,
or when its values have an order `pile` has to know. `pile` declares none.

## A declared property is a `[[properties]]` table

```toml
# .pile/types.toml, in an aux pile (pile guide aux)
version = "gitpile/1"

[[properties]]
name = "sensitivity"
on = ["pile"]
title = "how careful a change to the pile has to be"
levels = [
  { name = "low", means = "drafts and experiments: easy to put right" },
  { name = "medium", means = "what the people working here rely on" },
  { name = "high", means = "what reaches whoever uses what is built here" },
  { name = "critical", means = "what a release or a credential depends on" },
]
```

The table takes:

- `name`, a word. It is required. It is not `pile`, nor a type's name,
  nor a key the format gives: `type`, `name`, `source`, `target`, `title`,
  `description`, `id`, `path` and `headline`. Nor is it one letter from
  one of the first six, which would read as that key misspelled.
- `on`, a list of what may carry the property, at least one: `pile`, node
  types and edge types (`pile guide types`). It is required.
- exactly one of `levels` and `one-of`: the values it may take, as a list of
  inline tables, at least one. Each takes `name`, a word, and `means`, text
  that says what the value means. Both are required. **Levels** are in order,
  and are written from least to most. **One-of** values have no order.
- `title` and `description`, and no other key.

Nothing makes a declared property required, and none has a default: one
that is not given is unset, and is no finding.

A **measure** is a declared property whose values are levels. A pile, a node or
a link stands at one level of it, and levels compare only within their measure.
`pile impact` reads each measure a pile may carry, and gives a change's blast
radius on it: the highest level among the piles it touches. A change cannot
lower its own: a pile counts at the higher of its levels before and after it.

## A key of that name gives one of the values

```toml
# .pile/pile.toml
version = "gitpile/1"

[pile]
sensitivity = "high"
```

A key named as a declared property is that property wherever its `on` lists what
the table is: `[pile]` for `pile`, a `[[nodes]]` table of a node type, an
`[[edges]]` table of an edge type. It gives one value, as text. A one-of
property may give a list of them instead: `labels = ["docs", "tooling"]`. A
measure gives one level.

`pile show` prints each value with what it means, and for an aux pile
each property it declares, with its values.

## What doctor reports

| Code | When |
|---|---|
| `unknown-value` | what is given, or an item of its list, is not a value |
| `wrong-value` | it is not text, or it is a list where levels are declared |
| `wrong-on` | the key is on something the property's `on` does not list |
| `near-property` | a warning: a key of its own one letter from the name |

Such a value is not read. A `[[properties]]` table with a mistake of its own
declares nothing: until it is fixed, a key of its name is a key of its own
again. The warning refuses nothing: `sensitivty`, where `sensitivity` may be
written, is still read. Rename it if the property was meant.

## Every other rule is a query

The values are the one thing `pile` checks. "Every pile gives a sensitivity",
"at most one label" or "no critical pile relies on a low one" is a rule a
repository writes for itself, as a Datalog program (`pile guide query`):

```prolog
% the piles that give no sensitivity
gives(Pile) :- prop(Pile, sensitivity, _).
?- node(Pile, pile, _), !gives(Pile).
```

## A measure to copy

`sensitivity`, above, is a suggestion and not a part of `pile`: copy the table
into your aux pile, then rewrite it. The repository defines its own levels: how
many there are, what each is named, and what each means.
