#!/usr/bin/env bash
# Somebody declares a pile in a directory git ignores, and is told why no
# list would show it.
#
# The project ignores every db/, because one of them holds local data. The
# schema's directory is called db too. init declares it all the same, names
# the rule, and gives the git add -f that has git track the home. After it,
# the pile is in the list. A link they add later is ignored as well, until
# they run the same command again. A central home can be ignored too, by a rule its
# own path matches. (pile init --help, pile guide piles, pile guide adopt)
. "$JOURNEY_LIB"

repo
write README 'A shop.
'
write .gitignore '# local data
db/
'
pp init --set name=shop
lacks "warning" "init warns of nothing where git ignores nothing"
explain . 'The shop, released as one thing.'
commit "Start the shop"

say "I. a pile is declared in a directory git ignores"

write app/db/schema.sql 'create table orders (id int);
'
within app/db pp init --set name=db
says "pile      :/app/db" "init declares the pile all the same"
says "warning: git ignores :/app/db/.pile" "and warns that git ignores its home"
says 'by the rule "db/", at :/.gitignore:2' "naming the rule, its file and its line"
says "git add -f :/app/db/.pile" "and the command that has git track it"
explain app/db 'The schema every order is kept in.'

pp list
lacks "@db" "until then, the pile is in no list"
pp doctor
lacks "@db" "and doctor says nothing of it"
within app/db refuses init
exits 1 "declared again, it is a pile already"
says "git ignores it by the rule" "and the refusal says why no list has it"

say "II. they run the command init gave"

out=$(within app/db git add -f :/app/db/.pile 2>&1)
code=$?
typed "git add -f :/app/db/.pile"
exits 0 "git takes the command as init printed it, from the directory they are in"
pp list
says "@db    :/app/db" "the pile is in the list"
pp doctor
says "2 piles, nothing wrong" "and doctor reads it, and finds nothing wrong"
commit "Declare the schema"

say "III. a file added to the home later is ignored too"

write .pile/config "$(sed 's/^kind = .*/kind = auxiliary-gitpile/' .pile/config)
"
write .pile/types.toml 'version = "gitpile/1"

[[edge-types]]
name = "relies-on"
title = "one pile relies on what another is for"
source = ["pile"]
target = ["pile"]
'
write app/db/.pile/links.toml 'version = "gitpile/1"

[[edges]]
type = "relies-on"
target = "@shop"
title = "keeps orders for"
'
pp doctor
lacks "links.toml" "doctor does not name the file"
pp status --all
says ":/.pile/types.toml" "status lists a new file git sees"
lacks "links.toml" "and not the one git ignores"
pp show @db
lacks "keeps orders for" "so the link is not there"
git add -f :/app/db/.pile
pp status --all
says ":/app/db/.pile/links.toml" "the same command again, and status lists the file"
pp show @db
says "keeps orders for" "and the pile has its link"
pp doctor
says "2 piles, nothing wrong" "which doctor finds nothing wrong with"
commit "Link the schema to the shop"
same "$(git ls-files app/db/.pile | paste -sd ' ')" "app/db/.pile/config app/db/.pile/intent.md app/db/.pile/links.toml" "and the commit holds all three files"

say "IV. a central home is ignored when its own path matches a rule"

write .gitignore '# local data
db/
.pile/piles/
'
write services/billing/pay.rs 'fn pay() {}
'
within services/billing pp init --central --set name=billing --format json
field '.result.ignored.rule' '.pile/piles/' "in json, the result names the rule"
field '.result.ignored | "\(.file):\(.line)"' ':/.gitignore:3' "its file and its line"
field '.result.ignored.pile_seen' false "and that pile does not see the pile"
field '.next[0].command' 'git add -f :/.pile/piles/billing' "and the command that fixes it comes first in next"
git add -f :/.pile/piles/billing
pp list
says "@billing  :/services/billing" "once git tracks the home, the pile is in the list"

verdict
