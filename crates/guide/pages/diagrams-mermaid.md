+++
role = reference
summary = how to show a diagram as Mermaid, which GitHub draws by itself
see = diagrams
+++
`--as mermaid` writes a diagram as Mermaid: text that GitHub, and other
places where Markdown is read, draw by themselves. Use it to show a
diagram in a chat, a comment, an issue or a pull request's description,
where a picture would have to be stored somewhere. It writes no file
unless `-o` names one (`.mmd` or `.mermaid` asks for it without `--as`):
the Mermaid is the answer. In text it is printed as it is, in json it is
`result.mermaid`, and with `--format markdown` it is a block ready to
paste, after the diagram's file and before a line that says what its
marks mean.

Mermaid is a view, not a source. It lays the diagram out itself, so it
can look unlike the picture, and it leaves out what it cannot show, such
as a focus or a box's look: `result.dropped` lists it. Edit the
`.diagram` file, and write the Mermaid again; don't keep the Mermaid in a
file that is committed.

With `--since`, an edited diagram is written as its second version, each
element added marked `+`, each changed `~`, and what was removed put back
where it stood, marked `−`. A diagram that stands for something the
change touched marks it `~`. Every type of diagram is written.
