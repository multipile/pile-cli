The `pile` binary: the command line a person or an agent types, and how
every answer it gives is printed.

What belongs here is each command, its help, its refusals and their codes,
the envelope and agent mode, and the suite that drives the built binary
against a real git repository. Every command comes with at least one test
in that suite. How a command puts the stages of reading together belongs
here too: it reads a state of the repository once, and asks that reading
for only the stages it needs, and doctor gathers its one report from the
findings each stage returns. The one list of the layouts a repository may
keep its piles in belongs here, and is the only place that names them: a
command asks the layout a pile names, through that list, and never which
one it is, and what a layout's key may say and does is the layout's to
answer. How each stage reads does not belong here: a command asks the
storage interface, and never asks git itself, and it asks the layout where
the piles are before it reads them. Neither does
what holds across commands, or how a whole piece of work is carried out:
that is the guide's to say, and a help points to it.

Read this pile to find out what a command does, how it puts the stages of
reading together, and how its answer is printed. Change it when a command,
a flag, a refusal code or the shape of an answer is added, changed or
removed, or when how a command puts the stages together does.
