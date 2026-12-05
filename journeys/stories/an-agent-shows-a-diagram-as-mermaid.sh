#!/usr/bin/env bash
# An agent is asked in a chat how a project's piles fit together. It shows
# the diagram the project keeps as Mermaid, which the chat draws, rather
# than writing a picture. Later, on a branch that adds a store and changes
# the library, it writes the pull request's description, and shows the
# diagrams with what the branch changed marked.
#
# --as mermaid writes the diagram as Mermaid text, which a review platform
# draws by itself. Without -o it writes no file: the text is the answer, in
# text as it is, in json under result.mermaid, and in markdown as a block
# to paste with a line that says what its marks mean. .mmd and .mermaid
# endings ask for it without --as. With --since, an edited diagram is its
# second version with what was added, removed and changed marked +, − and
# ~, and one the change touched marks what it touched. (pile diagram render
# --help, pile guide diagrams)
. "$JOURNEY_LIB"

repo
pp init --set name=app
explain . 'The application.'
mkdir -p lib && within lib pp init --set name=lib
explain lib 'The library the application is built on.'
write lib/code.rs 'one
'
pp list --full --format json
app=$(jq -r '.result.piles[] | select(.name == "app") | .id' <<<"$stdout")
lib=$(jq -r '.result.piles[] | select(.name == "lib") | .id' <<<"$stdout")
write .pile/diagrams/layers.diagram "diagram dependency version=1 {
  title \"What the application is built on\"
  desc \"The application depends on its library.\"
  box app pile:id=\"$app\"
  box lib pile:id=\"$lib\"
  line app lib
}
"
write .pile/diagrams/flow.diagram 'diagram sequence version=1 {
  title "How a request is answered"
  desc "The application asks the library, and answers."
  actor app "app"
  actor lib "lib"
  call app lib "ask"
  reply lib app "answer"
}
'
commit "Declare the application, its library and two diagrams"

export AGENT=its-harness

say "I. in a chat, the agent shows a diagram as Mermaid"

pp diagram render --as mermaid --format markdown layers
says '```mermaid' "in markdown it is a block of Mermaid, to paste where Mermaid is drawn"
says 'flowchart TB' "a dependency diagram is a flowchart"
says '"app"' "with the application's box"
lacks '_+' "nothing changed, so no line says what marks mean"
same "$(ls layers.* 2>/dev/null)" "" "and no file is written"

pp diagram render --as mermaid flow
field .result.as mermaid "in json, it says it wrote Mermaid"
field -c '.result.mermaid | startswith("sequenceDiagram")' true "a sequence is a sequence diagram"
field .result.out null "and wrote no file"

pp diagram render -o docs/flow.mmd flow
field .result.as mermaid "-o's ending .mmd asks for Mermaid without --as"
same "$(head -n 1 docs/flow.mmd)" "sequenceDiagram" "and the file holds it"

say "II. on a branch, it shows what the branch changed"

git switch -q -c feature
write lib/code.rs 'two
'
write .pile/diagrams/flow.diagram 'diagram sequence version=1 {
  title "How a request is answered"
  desc "The application asks the library, which reads the store, and answers."
  actor app "app"
  actor lib "lib"
  actor store "store" as=store
  call app lib "ask"
  call lib store "read"
  reply lib app "answer"
}
'
commit "Read the store"

pp diagram render --as mermaid --since main... flow
field .result.change edited "the sequence was edited"
field -c '.result.marks' '["added"]' "it marks what was added"
field -c '.result.mermaid | contains("+ read")' true "the new message carries +"
field -c '.result.mermaid | contains("+ store")' true "and so does the new actor"

pp diagram render --as mermaid --since main... --format markdown layers
says '~ lib' "the library's box is marked, since its code changed"
says '_\~ stands for what this change touched_' "and a line says what the mark means, its ~ escaped so it stays in italics"

say "III. the person beside it reads the Mermaid as it is"

AGENT= pp diagram render --as mermaid --format text layers
same "$(head -n 1 <<<"$stdout")" "flowchart TB" "in text, the answer is the Mermaid itself"

verdict
