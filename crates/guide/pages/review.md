+++
role = workflow
summary = review a pull request by pile, against its task and each intent
needs = reading quality
see = read-a-change links boundaries intent
+++
## When to use

A branch is to be merged into another, through a pull request or not yet,
and you are to review it. This review says, for each pile the branch
changed, whether the task needed it and whether its intent admits it, and
reports only what the author has to act on. It fixes nothing.

## What to have first

- The branch, checked out, with the history it shares with its base. A
  checkout of one commit, as CI often makes, has no merge base.
- The task the branch was made for: the pull request's title and
  description, or the issue it closes. Without one, ask for it.

## Steps

### 1. Find the base

```sh
gh pr view --json title,body,baseRefName
git fetch origin <base>
```

Look for the branch the change is to merge into, and the task. In GitHub
Actions, `$GITHUB_BASE_REF` names the base too. With no pull request, the
base is the branch the work goes into, such as `main`.

### 2. See which piles the branch changed

```sh
pile gitdiff origin/<base>...HEAD
```

Look for a block per changed pile, with its intent's headline and each path with
its letter. `intent rewritten` and `declarations rewritten` mark a pile whose
intent or links the branch wrote. A path that moved between piles shows in both.

### 3. See the change's blast radius

```sh
pile impact origin/<base>...HEAD
```

Look for each measure's `blast radius`: the highest level among the changed
piles. A change cannot lower its own: a pile whose level it rewrote, or that it
removed, counts at the higher level it had. A measure the change broke or
removed is answered as the first side declares it: raise that. Read the piles by
the highest level each counts at on any measure, highest first. Read each pile
at the blast radius itself, on any measure, more closely: every changed line,
each hunk held to a sentence of its intent, and the pile at the other end of
each link the change touches, shown. With no level, no measure or an `unknown`
blast radius, read as the steps below say. No finding changes its level.

### 4. Read each changed pile, and answer for it

```sh
pile show <pile>
git diff origin/<base>...HEAD -- <path>
```

Look for the sentence of the intent each part of the change is held to,
and quote it. Then give the pile its two answers. Read the lines a pile at
a time, now that you know what the pile is for.

### 5. Compare what the branch rewrote, and hold the links

```sh
pile show <pile> --at origin/<base>
pile show <aux pile>
```

For a pile marked `intent rewritten`, look for whether the branch's intent is
worse than the base's, as `quality` says. For one marked `declarations
rewritten`, look for each link it added, removed or retitled. Under each changed
pile's `links`, hold each link to or from it to what the change did. `next`
names the aux pile that creates each type: show it for its `do` and `dont`.
Where the change makes one pile use another, look for a link that says so.

### 6. Ask doctor

```sh
pile doctor
```

Look for its exit code, and for findings in the piles the change touched.

## Done when

- The blast radius was given, on each measure there is.
- Every changed pile was read whole, and has its two answers.
- Each part of the change is held to a quoted sentence of its intent.
- Each rewritten intent was compared with its base, each link held to its type.

## What to hand back

The `**Pile review**` title line, the blast radius directly under it, then the
findings, and nothing else, as `pile guide quality` shows. The blast radius is
given even with no finding, unless no measure is declared. A pile is named only
where it has a finding. Leave out the `pile gitdiff` table, posted on its own,
and doctor unless it found something. Change nothing, and post only where asked.
