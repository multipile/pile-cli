+++
role = reference
summary = which few piles to declare first, and how to propose them
see = adopt refine intent leaves relies-on agent-mode gitpile-layouts
+++
A first adopt declares a small group of piles that connect, and leaves the
rest. It has to be worth it on the day: somebody new to the project reads
the map, and knows where the work happens and what depends on what.

## Choose three to five that connect

A pile is one directory and all under it, less any pile inside it. Look for
one that is something, such as a service, a package or a set of documents.
One that only groups others, such as `packages/`, is not, and neither is
`tests/`. Weigh each by:

- **Work.** It changes often, so many changes will read its intent.
- **Reach.** Others rely on it, so a change there is owed elsewhere.
- **Risk.** A mistake there costs money, data, access or a promise.
- **Surprise.** Its name does not say what matters in it, such as pricing
  rules in `utils/`. Name the pile for what matters.

Start from the heaviest. Add what it relies on and what relies on it. Stop
once the map would tell a newcomer how the main thing the project does is
done, and at five at most. Fewer is right in a small project.

- When one thing is spread over two directories, use the one that holds both,
  even `src/`, if one sentence is true of all in it, or leave it for later.
- When nothing connects, propose the one or two heaviest, with no link and
  no map. Never invent a link.

## Say each in one plain sentence

Say what the pile is for in the project's own words: "Charges each customer
once a month." Hold each verb to the code: a `send` may only write to a log.
Say what does not go there only when you know it, and what ended up there
without being meant to. The person's wording wins over yours, file names too.

## Give each link its evidence

A link goes from the pile that relies on another to the one it relies on.
Propose one only where you read the line that shows it, best of all the
call. CI files and task runners show nothing. Leave out what is incidental. When
two piles rely on each other, propose the link that says more. The hand-back
names each one you left out.

## Propose it in one short message

The person may never have heard of piles, and may read only the start, the
table and the questions. So put each thing they decide in one of those, and
use at most 200 words besides the table. Give the reason that is true of
this project. The best is something its own files say of a directory that
the code shows is false: compare each candidate's README or description with
what it does. If you do not know what has gone wrong there before, ask.

```markdown
I suggest a short note on 3 directories, so that people and coding agents
know what each is for before they change it. A directory with such a note is
called a pile. All the notes go in one new directory, `.pile/`. Here, the
README says `billing/` never retries, and it does.

| Pile | What it is for | Why this one |
|---|---|---|
| `web/` | The pages a customer sees. | changes most: 41 commits this year |
| `billing/` | Charges each customer once a month. | a retry can charge twice |
| `ledger/` | Keeps every charge. (guess) | the other two rely on it |

The web pages charge through billing, which records in the ledger.

It is one commit on this branch, and no code changes. Somebody has to correct
a note when its directory changes or moves. Left for later: `search/`, unused.

1. Is each sentence right? Fix any, above all the one marked as a guess.
2. May I add these too? I suggest both.
   - A few lines in `AGENTS.md`, or no agent will know to read the notes.
     They then need a program installed, also called `pile`: multipile.dev.
   - A note for the whole project, "The shop: what it sells.", and with it a
     small map of the three, drawn from the sentence under the table.
```

The sentence under the table names every link. It is the map's `desc`, word
for word, which the picture does not show. Keep the lines that show the links
for the hand-back, or until they ask. Declare the piles centrally, all in the
`.pile/` at the top, so that no other directory gains a file. Put each in its
own directory, the tree, only when they ask, or when each has owners who review
only their own. Then warn of one shipped whole, or whose changes a tool counts.
A rule such as `db/` ignores a central pile named `db` too: name it otherwise.

## Read the answer for what it covers

- A plain yes covers the whole message, and a yes with edits the edited one.
  A fact they add goes in as one more sentence.
- When they answer one question, or say they read only a part, the rest is
  not agreed. Ask about it alone, in a few lines that end in the choice.
- When they ask to see it first, write the files, commit nothing, and show
  each changed sentence and the map's words. Then wait again.

## When the person doubts it

Answer from this project: a question nobody here could answer, and the note
that would. Then offer less, and name what would do without piles, such as
correcting a false line: if they choose that, make that change alone, and end.
Without the note for the whole project there is no link and no map. If they
would not use it, say that no is a good answer. With nobody to answer, hand
the message back, and declare nothing.
