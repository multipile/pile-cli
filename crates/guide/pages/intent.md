+++
role = reference
summary = what an intent says, first in a sentence, then sharpened
see = write-an-intent boundaries boundary-note links doctor
+++
A pile's intent, the `intent.md` in its home, says why the subtree is a pile. It
is the one thing about a pile that neither git nor `pile` can work out, so
a person has to agree to it. It has two levels. A **first intent** is a
plain sentence. A **sharp intent** says enough to settle whether a change
belongs. Both are right: start with the first, and sharpen it when the
pile needs it.

## A first intent is one plain sentence

```markdown
Charges each customer once a month.
```

It says what the pile is for, in the words the project uses. "Handles
billing" will do. Add what does not belong only if you know it. It has to
be true and agreed to, and it does not have to be complete.

## Sharpen it when a sentence is not enough

Any of these is the time, and none of them is a mistake in the first one:

- somebody could not tell from it whether a change belonged;
- two piles both seem to admit the same file;
- the pile keeps taking in things nobody meant it to.

Then propose a sharp one (`pile guide write-an-intent`). Until then, a
change a first intent does not settle is no boundary note. The same pile,
sharpened:

```markdown
The only place that decides what a customer owes, and asks for it.

Prices, discounts, retries of a failed charge and the payment provider's
API belong here. How an invoice looks does not, and neither does anything
that only reads what was charged.

Read this pile to find out when and why a customer is charged. Change it
when the pricing changes, or the payment provider does.
```

## A sharp intent has three parts

A sharp intent ends with its closing pair, and a first one has none: that
is how a reader tells them apart.

- **The headline** is the first paragraph, and at either level it is what
  `pile doctor` and `pile which` print beside the pile. Sharp, it claims
  what the pile owns or hides: what is decided here and nowhere else, or
  what nothing outside has to know. "Handles billing" admits anything near
  billing. "The only place that decides what a customer owes" does not.
- **What belongs**, and at least one sort of thing that does not, which a
  reader could expect to find here. Write it so that a diff alone settles
  it: "anything that knows git", not "anything too low-level". Do not say
  which pile holds it instead. Name in a few words each part other piles
  rely on, so that a link's title may name it.
- **The closing pair** is the last two sentences. The first names the
  question somebody opens the pile with. The second names where a change
  comes from, a source somebody can point at today, and not "when needed".

Hold a sharp intent to four tests:

- From the headline alone, a stranger can say whether a new file belongs.
- Four plausible changes, one of which belongs in the parent, each have a
  sentence that admits or refuses them.
- No sentence needs editing when the code changes and the purpose does not.
- The closing pair would be untrue under a sibling pile.

## What an intent leaves out, at either level

- A heading: `pile` says where the pile is. `pile doctor` warns of one.
- The piles it holds, and what it is to another pile. `pile list` shows
  the first, and a link says the second (`pile guide links`).
- How the pile is built inside, and what changes when the code does and
  the purpose does not: a file name, a function, a count.

## Keep it true

Read a pile's intent before you change the pile. When a change makes a
sentence untrue, replace it in the same commit, and add none beside it. When
the intent and the files already disagree, report it, and say which of the
two your change followed.

`pile show` says how many commits have changed the pile since its intent
was written: with many, ask whether it is still true. An intent nobody
agreed to is worse than none, because `pile doctor` passes it.
