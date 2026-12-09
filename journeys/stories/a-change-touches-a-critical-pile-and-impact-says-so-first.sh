#!/usr/bin/env bash
# Somebody is about to open a pull request, and wants to know how careful
# its reader has to be before anybody reads a line of it. Their repository
# declares a measure, sensitivity, and some of its piles stand at a level
# of it. So they ask what the change touches at its highest.
#
# impact names its revisions as gitdiff does, and touches the piles gitdiff
# lists as changed. For each measure, a declared property whose values are
# levels and that a pile may carry, its first line is the blast radius: the
# highest level among the touched piles, with what that level means. Then
# comes each touched pile with the level it stands at, highest first. A
# pile that gives no level is unknown, and listed last, and when every
# touched pile is unknown so is the blast radius. A change in no pile is
# printed under in no pile, and has no level. A change cannot lower its own
# blast radius: a pile whose level it rewrote counts at the higher of the
# two, and a pile it removed at the level it had. Nor can it take away the
# measure it is read by: one whose table the change broke is answered as the
# first side declares it, and says so. impact judges nothing, and
# exits 0 whatever the levels are: a gate reads the json, where the blast
# radius of one measure is result.measures.<name>.blast_radius. With no
# measure declared, it says so. (pile impact --help, pile guide properties)
. "$JOURNEY_LIB"

repo
within . pp init --set name=top
explain . 'The whole repository.'
mkdir -p release site notes words
within release pp init --set name=release
explain release 'What builds and signs a release.'
within site pp init --set name=site
explain site 'The pages people read.'
within notes pp init --set name=notes
explain notes 'Notes nobody ships.'
within words pp init --set kind=auxiliary-gitpile --set name=words
explain words 'The words this repository talks about its piles in.'
write release/sign.sh 'sign
'
write site/index.md 'welcome
'
write notes/todo.md 'one thing
'
commit "Declare the piles"

say "I. before the repository declares a measure, impact says there is none"

write notes/todo.md 'two things
'
pp impact
exits 0 "impact exits 0"
says "no measure is declared, so the change has no blast radius" "it says no measure is declared"
says "pile guide properties" "and names the page that says how to declare one"
ask impact --format json
field -c '.result.measures' '{}' "its result holds no measure"
field '.next[0].command' "pile guide properties" "and next names the page too"
git checkout -q notes/todo.md

say "II. the aux pile declares sensitivity, and three piles say where they stand"

write words/.pile/types.toml 'version = "gitpile/1"

[[properties]]
name = "sensitivity"
on = ["pile"]
title = "how careful a change to the pile has to be"
levels = [
  { name = "low", means = "drafts: a wrong change is put right in a minute" },
  { name = "high", means = "what the people who use our builds read" },
  { name = "critical", means = "what signs a release" },
]
'
write release/.pile/pile.toml 'version = "gitpile/1"

[pile]
sensitivity = "critical"
'
write site/.pile/pile.toml 'version = "gitpile/1"

[pile]
sensitivity = "high"
'
write notes/.pile/pile.toml 'version = "gitpile/1"

[pile]
sensitivity = "low"
'
pp doctor
exits 0 "doctor finds nothing wrong, and @top, which gives no level, is no finding"
commit "Declare sensitivity, and where each pile stands"

say "III. a branch that only touches the notes has a low blast radius"

git switch -q -c work
write notes/todo.md 'two things
'
commit "Another thing to do"
pp impact main...HEAD
says "where HEAD left main" "impact names its revisions as gitdiff does"
says "sensitivity  low < high < critical  how careful a change to the pile has to be" \
	"the measure heads its block, with its levels from least to most"
says "   blast radius  low  drafts: a wrong change is put right in a minute" \
	"its first line is the blast radius, with what the level means"
says "   low           @notes  :/notes  " "then the pile the change touched, at its level"
lacks "@release" "a pile the change did not touch is not listed"
says "1 of 5 piles changed" "and the last line counts the touched piles"

say "IV. one more commit touches the release pile, and impact says so first"

write release/sign.sh 'sign --hard
'
write site/index.md 'welcome back
'
write README.md 'read me
'
commit "Sign harder, and say so on the site"
pp impact main...HEAD
exits 0 "impact exits 0 whatever the levels are"
says "   blast radius  critical  what signs a release
   critical      @release  :/release  " "the blast radius is the highest level among the touched piles, and comes first"
says "   high          @site  :/site  " "then each pile, highest first"
says "what the people who use our builds read" "each with what its level means"
says "   unknown       @top  :/  " "a pile that gives no level is unknown, and listed last"
pp gitdiff main...HEAD
says "4 of 5 piles changed" "the touched piles are the ones gitdiff lists as changed"

say "V. a gate of the repository's own reads one measure from the json"

ask impact main...HEAD --format json
exits 0 "in json too, impact exits 0"
field '.result.measures.sensitivity.blast_radius.name' "critical" \
	"the blast radius of one measure is read without walking the piles"
field '.result.measures.sensitivity.blast_radius.rank' 3 "with its rank among the levels"
field '.result.measures.sensitivity.piles | map(.name) | join(" ")' "release site notes top" \
	"its piles are highest first, and the unknown one last"
field -c '.result.measures.sensitivity.piles[3].level' 'null' "an unknown level is null"
field '.next[0].command' "pile gitdiff main...HEAD" "next names gitdiff, for the paths"

say "VI. a change that touches no pile with a level has an unknown blast radius"

git switch -q main
git switch -q -c tidy
write README.md 'read me first
'
commit "A read-me"
pp impact main...
says "   blast radius  unknown  no pile the change touched gives a level" \
	"when every touched pile is unknown, the blast radius is unknown, said plainly"
ask impact main... --format json
field -c '.result.measures.sensitivity.blast_radius' 'null' "and null in json"
refuses impact main... work tidy
exits 2 "three revisions are a mistake in what was typed, as for gitdiff"

say "VII. a change that calls the release pile low, and removes the site pile, is still read at what they were"

write release/.pile/pile.toml 'version = "gitpile/1"

[pile]
sensitivity = "low"
'
git rm -rq site/.pile
commit "Nothing here is critical any more"
pp impact main...
exits 0 "impact still exits 0"
says "   blast radius  critical  what signs a release" \
	"the change cannot lower its own blast radius"
says "(the change rewrote it from critical to low)" \
	"the pile's line says both levels, and that the change rewrote it"
says "   high          @site  :/site  " "a pile the change removed counts at the level it had"
says "(the change removed it)" "and its line says the change removed it"
says "2 of 4 piles changed, 1 removed" "the last line counts it apart"
ask impact main... --format json
field '.result.measures.sensitivity.piles[0] | "\(.level.name) \(.from.name) \(.to.name) \(.rewritten)"' \
	"critical critical low true" "a program sees both levels without reading the text"
field '.result.measures.sensitivity.piles[1] | "\(.name) \(.level.name) \(.removed)"' \
	"site high true" "and which pile the change removed"

say "VIII. a change that breaks the measure's own table is still read by it"

git switch -q main
git switch -q -c careless
write release/sign.sh 'sign --quick
'
write words/.pile/types.toml 'version = "gitpile/1"

[[properties]]
name = "sensitivity"
on = ["pile"]
title = "how careful a change to the pile has to be"
levels = [
  { name = "low", means = "drafts: a wrong change is put right in a minute" },
  { name = "high" },
  { name = "critical", means = "what signs a release" },
]
'
commit "Sign quicker, and tidy the levels"
pp impact main...
exits 0 "impact still exits 0, and judges nothing"
lacks "no measure is declared" "it does not say the repository declares no measure"
says "   its table is not read at the second side, and pile doctor says why: answered as the first side declares it" \
	"the measure's block says first that it is answered from the first side, and why"
says "   blast radius  critical  what signs a release" "and the blast radius is still critical"
ask impact main... --format json
field '.result.measures.sensitivity.fallback' "unread" "a program can test for it"
field '.next[0].command' "pile doctor" "and next names doctor, which says what is wrong with the table"

verdict
