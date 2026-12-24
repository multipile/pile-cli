+++
role = workflow
summary = give a project its first few piles, linked and drawn as a map
needs = first-piles first-map
see = first-answer refine intent leaves links diagrams gitpile-layouts commit-a-change agent-mode
+++
## When to use

A project in git declares no pile, and somebody asked for piles. You declare
the few that help most, link them, and draw them as a map. You move no file,
and change none but a rules file. To add to piles, use `pile guide refine`.

## What to have first

- The person who owns the project: you wait for them, often twice.
- The repository's own rules for a commit, such as its AGENTS.md.

## Steps

### 1. Make sure no pile is declared yet

```sh
pile list
git status --short
```

Look for `no pile in`, or for an empty `piles` in json. If it names piles,
stop. Changes not committed yet are somebody's work: leave them out.

### 2. See what the project is, and where its work happens

```sh
git ls-files
git log --since='1 year ago' --format='%an: %s' -- <dir>
```

Look for the directories that are something, then run the second for each:
it lists the commits that changed it, by author. Count none by a bot. Read
the README, and what each candidate does. With little history, go by that.

### 3. Choose the group, propose it, and wait

```sh
git grep -n -F '<dir>/' -- ':!<dir>'
git grep -n -E '(import|from|use|require).*<module>' -- ':!<dir>'
git check-ignore -v .pile/config .pile/piles/<name>/config
```

Run each for each candidate, the second worded as its language imports, by
module or package name. The last exits 1 where git ignores nothing: change a
name it does. Look for what relies on what: the group is the few that matter
most and connect. The page `first-piles`, below, says how to choose and
propose it. Stop, and wait. Then print `pile guide first-answer`, which says
what their answer covers. Make only that, and ask again about the rest.

### 4. Declare each pile, the top first

```sh
pile init --set name=<name> --set kind=auxiliary-gitpile
cd <dir> && pile init --central --set name=<name>
pile list
```

Run each from the top, and replace the whole of each `intent.md` with its
agreed sentence. The top takes no `--central`; leave it out of the rest too if
they chose the tree. When init warns that git ignores the home (in json,
`result.ignored`), run the `git add -f` it prints. Look for every pile listed.
The kind is for the link type: with no link, omit it, and skip step 5.

### 5. Link them, and draw the map

```sh
pile list --full
pile doctor
pile diagram render map --as mermaid --format text
pile diagram render map -o <a directory outside the repository>/map.png
```

Write the link type, the links and the map as the page `first-map` gives
them. Then run each `git add -f` of step 4 again, for the new files. Look for
doctor exiting 0, and at the picture: the whole group, no label over another,
only what was agreed.

### 6. Write the section, and make one commit

```sh
pile guide --agents
pile doctor
pile status --all --brief
```

Write the section, if agreed, near the start of each rules file (`pile guide
agent-mode`), and what else they want after it. Look for doctor exiting 0, and
for status to show only `.pile/` and rules files as yours. Commit only those.

## Done when

- `pile doctor` exits 0. The person agreed to all the piles and map say.
- The map shows the group and its links, or you said there was none.
- One commit holds the piles' homes and the rules files, and nothing else.

## What to hand back

The map first, as Mermaid and as the picture. Then the commit's id, the line
that shows each link, any word they have not seen, what looked wrong in the
project, and two or three things to add next.
