+++
role = reference
summary = what an aux pile is, how to make one, and what it may declare
see = types properties declarations links piles
+++
An aux pile, an auxiliary pile, is a pile whose config says
`kind = auxiliary-gitpile`. It is the only place a type is created, or a
property declared. A repository that wants its own words, such as a type
for what lives outside it, holds an aux pile that declares them.

## Make the top pile one

The top pile may be the aux pile, and with a few types it is the simplest
place for them: it needs no directory of its own.

```sh
pile init --set name=<name> --set kind=auxiliary-gitpile
```

Where the top pile is declared already, change the line in its
`.pile/config` to `kind = auxiliary-gitpile`. Nothing else about the pile
changes, and its intent stays what it was.

## Or give the words a pile of their own

Do so when there are many, or when other people look after them.

```sh
mkdir -p words && cd words
pile init --set name=words --set kind=auxiliary-gitpile
```

`pile init` writes the config and the intent, as for any pile. Answer the
intent: say what words the aux pile gives the repository, and why.
`pile init --help` says what else it takes.

## What it declares, and where

An aux pile creates a type with a `[[node-types]]` or `[[edge-types]]`
table in any `.toml` file in its `.pile/`, by convention `types.toml`
(`pile guide types`). It may not create `pile`, or write or change a
type another aux pile created.

It declares a property with a `[[properties]]` table: what may carry it,
and the values it may take, which `pile doctor` then checks wherever a
key of that name is written (`pile guide properties`).

Any other key a node, a link or `[pile]` carries is a key of its own, and
no table declares it (`pile guide declarations`). When the repository
agrees on what one holds, the aux pile's intent says so: "a link's
`through` is the protocol it speaks."

An aux pile is a pile, so it writes nodes and links as any pile does
(`pile guide links`).

A `[[node-types]]`, `[[edge-types]]` or `[[properties]]` table in a pile
that is not an aux pile declares nothing, and `pile doctor` reports it as
`types-outside-aux`.

## See what an aux pile declares

```sh
pile show @piles     # its types and its properties, with their values
pile doctor          # every type, property, node and link checked
```
