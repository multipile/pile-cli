#!/usr/bin/env bash
# An agent is asked to bring piles to a shop's project, which has a history
# and no pile, and it has never heard of pile. It runs a bare pile, is sent
# to the guide, finds the workflow for a project with no pile, and carries
# it out from the top. It does not lay the whole project out: it picks the
# few parts that matter most and rely on each other, proposes them, and
# leaves the rest for later. The person here agrees at once. The piles are
# kept centrally, all in the .pile/ at the top, so no other directory gains a
# file. Each first intent is one plain sentence, and doctor takes it. The link
# type, the links and the map are the guide's own files to copy, with this
# project's ids written in. It ends with a map somebody can look at, and one
# commit.
# (pile guide --help, pile guide adopt, pile guide first-piles,
# pile guide first-answer, pile guide first-map)
. "$JOURNEY_LIB"

repo
write README.md 'The shop: what it sells, and how it is paid.
'
write web/pay.ts 'import { charge } from "../billing/run";
'
write billing/run.ts 'import { record } from "../ledger/book";
export const charge = () => record(1);
'
write ledger/book.ts 'export const record = (n: number) => n;
'
write search/index.ts 'export {};
'
commit "Start the shop"
write billing/run.ts 'import { record } from "../ledger/book";
export const charge = () => record(4);
'
commit "Raise the price of tea"

export AGENT=its-harness

# The commands one step of the workflow says to run, a line each.
run_of() { # <step, from 1>
	jq -r ".result.pages[0].workflow.steps[$(($1 - 1))].run[]" <<<"$adopt"
}

# The nth block of a kind on the page of files to copy, as the page has it.
to_copy() { # <toml|kdl> <which, from 1>
	jq -r '.result.pages[] | select(.name == "first-map") | .text' <<<"$adopt" |
		awk -v fence="\`\`\`$1" -v want="$2" '
			$0 == fence { n++; on = (n == want); next }
			/^```/ { on = 0 }
			on'
}

say "I. the agent arrives, and is sent to the guide"

ask
says "pile guide adopt | claude" "a bare pile with no pile to say where it is prints the help, which starts at the adopt workflow"
pp guide
field '.result.pages | map(.name) | join(" ")' "start piles paths" "pile guide is the start page, then the pages it needs"
field '.result.pages[0].text | contains("pile guide adopt")' true "and the start page names the workflow for a project with no pile"

say "II. it finds the workflow, and reads it whole"

pp guide --list
field '[.result.pages[] | select(.role == "workflow") | .name] | join(" ")' \
	"adopt commit-a-change read-a-change refine review start-a-change write-an-intent" \
	"the list gives the workflows a role of their own"
pp guide adopt
adopt=$stdout
field '.result.pages | map(.name) | join(" ")' "adopt first-piles first-map" "the workflow comes with how to choose the first piles, and the files to copy"
field '.result.pages[0].workflow | keys | join(" ")' "done_when first hand_back steps when" "and its parts, each under its own key"
field '.result.pages[0].workflow.steps | length' 6 "six steps"

say "III. step 1: no pile is declared yet"

same "$(run_of 1 | paste -sd '|')" "pile list|git status --short" "the step names the commands to run"
pp list
field '.result.piles | length' 0 "there is no pile yet, so the workflow is the right one"

say "IV. step 2: what the project is, and where its work happens"

same "$(run_of 2 | head -1)" "git ls-files" "the step reads the project with git"
same "$(run_of 2 | tail -1)" "git log --since='1 year ago' --format='%an: %s' -- <dir>" "then counts the commits that changed each candidate"
same "$(git log --since='1 year ago' --oneline -- billing | wc -l | tr -d ' ')" 2 "billing changed twice"
same "$(git log --since='1 year ago' --oneline -- web | wc -l | tr -d ' ')" 1 "and the web pages once"

say "V. step 3: the few that connect, proposed"

same "$(run_of 3 | head -1)" "git grep -n -F '<dir>/' -- ':!<dir>'" "the step searches for what names each candidate from outside it"
same "$(git grep -n -F 'billing/' -- ':!billing' | cut -d: -f1)" "web/pay.ts" "the web pages rely on billing"
same "$(git grep -n -F 'ledger/' -- ':!ledger' | cut -d: -f1)" "billing/run.ts" "billing relies on the ledger"
same "$(git grep -n -F 'search/' -- ':!search')" "" "and nothing relies on search, which is left for later"
same "$(run_of 3 | tail -1)" "git check-ignore -v .pile/config .pile/piles/<name>/config" "the step asks whether git would ignore where the piles are kept"
same "$(git check-ignore -v .pile/config .pile/piles/{web,billing,ledger}/config)" "" "and git ignores none of them"
# The proposal: web, billing and ledger, a sentence each, and the sentence
# that joins them, which the map will carry. Then two questions: is each
# right, and may the section, and a note for the shop with the map, go in too.
# The person says yes to both, so one message is enough.
same "$(jq '.result.pages[0].text | contains("print `pile guide first-answer`")' <<<"$adopt")" true "once the person answers, the step sends the agent to one more page"
pp guide first-answer
field '.result.pages[0].text | contains("A plain yes covers the whole message")' true "which says that a plain yes covers it all"

say "VI. step 4: each pile is declared, and its intent is one sentence"

same "$(run_of 4 | tail -1)" "pile list" "the step ends by listing what was declared"
pp init --set name=shop --set kind=auxiliary-gitpile
field .result.path ":/" "the top is declared first, of the kind that may hold the link type"
same "$(grep -c 'one plain sentence' .pile/intent.md)" 1 "and the question it is left with asks for one plain sentence"
same "$(run_of 4 | sed -n 2p)" "cd <dir> && pile init --central --set name=<name>" "each of the rest is declared centrally, from its directory"
for dir in web billing ledger; do
	within "$dir" pp init --central --set "name=$dir"
	field .result.inside ":/" "$dir is declared inside the shop"
	field .result.home ":/.pile/piles/$dir" "and kept at the top"
done
refuses doctor
field '[.result.piles[].problems[].code] | unique | join(" ")' "intent-unanswered" "doctor reports each question still to answer, and nothing else"
write .pile/intent.md 'The shop: what it sells, and how it is paid.
'
write .pile/piles/web/intent.md 'The pages a customer sees.
'
write .pile/piles/billing/intent.md 'Charges each customer once a month.
'
write .pile/piles/ledger/intent.md 'Keeps every charge.
'
pp list
field '.result.piles | map(.name) | sort | join(" ")' "billing ledger shop web" "every pile declared is in the list"
pp doctor
field '[.result.piles[] | .problems, .warnings | length] | add' 0 "a plain sentence is a whole first intent: doctor finds nothing wrong"

say "VII. step 5: the links and the map, from the guide's own files"

write .pile/types.toml "$(to_copy toml 1)"
write .pile/piles/web/links.toml "$(to_copy toml 2)"
write .pile/piles/billing/links.toml "$(to_copy toml 2 |
	sed 's/@billing/@ledger/; s/charges customers through/records charges in/')"
pp list --full
map=$(to_copy kdl 1)
for dir in web billing ledger; do
	id=$(jq -r --arg name "$dir" '.result.piles[] | select(.name == $name) | .id' <<<"$stdout")
	map=$(sed "/^  box $dir /s/<id>/$id/" <<<"$map")
done
write .pile/diagrams/map.diagram "$map"
pp doctor
exits 0 "doctor holds the map to the piles and the links it stands for, and exits 0"
pp diagram render map --as mermaid
field '.result.mermaid | contains("charges via")' true "the map is text to paste into the answer"
pages=$(mktemp -d)
pp diagram render map -o "$pages/map.png"
same "$(test -s "$pages/map.png" && echo drawn)" drawn "and a picture to look at, outside the repository"
rm -r "$pages"

say "VIII. step 6: the section is written, and one commit holds it all"

same "$(run_of 6 | paste -sd '|')" "pile guide --agents|pile doctor|pile status --all --brief" \
	"the step prints the section, then asks doctor, then status"
ask guide --agents
printf '%s\n' "$stdout" >AGENTS.md
same "$(head -1 AGENTS.md | grep -cE '^## Piles \([0-9]{4}-[0-9]{2}-[0-9]{2}\)$')" 1 "the section's heading carries the date its text last changed"
same "$(grep -c 'pile guide' AGENTS.md)" 1 "and it sends the next session to pile guide"
pp doctor
exits 0 "doctor exits 0"
pp status --all --brief
field '[.result.piles[] | .changed] | add' 0 "no file the project had is changed"
commit "Give the shop its first piles"
same "$(git show --name-only --format= HEAD | grep -cvE '^\.pile/|^AGENTS\.md$')" 0 "one commit holds the .pile/ at the top and AGENTS.md, and nothing else"

say "IX. what the next session gets from it"

pp show @billing --format text
says "records charges in" "billing says what it relies on"
says "charges customers through" "and what relies on it"
pp which search/index.ts --format text
says "@shop" "what was left for later is in the pile at the top, until a refine gives it one of its own"

verdict
