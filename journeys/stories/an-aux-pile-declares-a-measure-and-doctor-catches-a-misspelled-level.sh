#!/usr/bin/env bash
# Somebody wants to know how careful a change to each pile has to be, so
# that a change which touches a sensitive pile is seen as one. A key of its
# own would not do: a misspelled level would read as a level nobody
# defined, with nothing to say so. So their aux pile declares a measure,
# sensitivity, with the levels the repository means by it. A pile then
# stands at one level, show prints it with what it means, and doctor
# catches a level that is none of them, and the measure written where it
# is not declared to be.
#
# A declared property is a [[properties]] table in an aux pile: its name,
# what it is on, and the values it may take, each with what it means, as
# levels, from least to most, or one-of. show of the aux pile lists it
# under properties, and show of a pile prints each value it gives with
# what the value means. doctor reports a value that is none of the
# property's as unknown-value, and a declared property on something its on
# does not list as wrong-on. A property nobody gives is unset, and is no
# finding. A key nobody declares stays a key of its own, and one a letter
# from a declared property's name is read with a warning, near-property,
# which refuses nothing. A query reads a level's rank from value. (pile
# guide properties, pile show --help, pile doctor --help, pile query --help)
. "$JOURNEY_LIB"

repo
within . pp init --set name=top
explain . 'The whole repository.'
mkdir -p release notes words
within release pp init --set name=release
explain release 'What builds and signs a release.'
within notes pp init --set name=notes
explain notes 'Notes nobody ships.'
within words pp init --set kind=auxiliary-gitpile --set name=words
explain words 'The words this repository talks about its piles in.'
commit "Declare the piles"

say "I. the guide says what a declared property is, and suggests a measure"

pp guide properties
says '[[properties]]' "the page shows the table that declares one"
says 'name = "sensitivity"' "and a measure to copy, sensitivity"
says 'The repository defines its own' "whose levels are the repository's to define"
says '`pile` declares none' "since pile declares none itself"

say "II. the aux pile declares the measure, with the levels it means"

write words/.pile/types.toml 'version = "gitpile/1"

[[node-types]]
name = "external"
title = "something outside the repository that a pile relies on"

[[properties]]
name = "sensitivity"
on = ["pile"]
title = "how careful a change to the pile has to be"
levels = [
  { name = "low", means = "drafts: a wrong change is put right in a minute" },
  { name = "high", means = "what the people who use our builds run" },
  { name = "critical", means = "what signs a release" },
]
'
pp show @words
says "properties sensitivity  levels  on pile  how careful a change to the pile has to be" \
	"show lists the measure under properties: its name, levels, what it is on, and its title"
says "low       drafts: a wrong change is put right in a minute" \
	"and under it each level with what it means, from least"
says "critical  what signs a release" "to most"
ask show @words --format json
field '.result.properties[0].kind' "levels" "its result says the values are levels"
field -c '.result.properties[0].values[2]' \
	'{"name":"critical","rank":3,"means":"what signs a release"}' \
	"and holds each level with its rank and what it means"
pp doctor
exits 0 "doctor finds nothing wrong: no pile gives the measure yet, and unset is no finding"

say "III. a pile stands at a level, and show says what the level means"

write release/.pile/pile.toml 'version = "gitpile/1"

[pile]
sensitivity = "critical"
owner = "the release team"
'
write notes/.pile/pile.toml 'version = "gitpile/1"

[pile]
sensitivity = "low"
'
pp show @release
says "sensitivity critical  what signs a release" \
	"show prints the level the pile stands at, with what it means"
says "owner     the release team" "and a key nobody declares as it always did"
ask show @release --format json
field -c '.result.declared.sensitivity.values' \
	'[{"name":"critical","rank":3,"means":"what signs a release"}]' \
	"its result holds the level with its rank"
pp query '?- prop(Pile, sensitivity, Level), value(sensitivity, Level, Rank, _), Rank > 1.'
says "@release" "a query finds the piles above the lowest level by the rank of theirs"
lacks "@notes" "and leaves out the one at the lowest"
pp doctor
exits 0 "doctor exits 0: each level given is one of the measure's"

say "IV. a misspelled level is caught, where it is written"

write notes/.pile/pile.toml 'version = "gitpile/1"

[pile]
sensitivity = "hgih"
'
refuses doctor
says ":/notes/.pile/pile.toml:4:15" "doctor points at the value, by its line and column"
says 'sensitivity is "hgih", and its levels are low, high and critical' \
	"and says the level is none of the measure's, naming each one"
ask doctor --format json
field '.result.piles[] | select(.name == "notes") | .problems[0].code' "unknown-value" \
	"the finding's code is unknown-value"
pp show @notes
lacks "hgih" "show leaves the value out, since it is not read"
write notes/.pile/pile.toml 'version = "gitpile/1"

[pile]
sensitivity = "high"
'
pp doctor
exits 0 "with the level spelled right, doctor exits 0 again"

say "V. the measure is checked only where it is declared to be"

write .pile/nodes.toml 'version = "gitpile/1"

[[nodes]]
type = "external"
name = "signing-service"
sensitivity = "critical"
'
refuses doctor
says ":/.pile/nodes.toml:6:1" "doctor points at the key on the node"
says "sensitivity is a declared property on pile, and this is a node of type external" \
	"and says the measure is on piles, and this is an external"
ask doctor --format json
field '.result.piles[] | select(.name == "top") | .problems[0].code' "wrong-on" \
	"the finding's code is wrong-on"
sed -i 's/^on = \["pile"\]/on = ["pile", "external"]/' words/.pile/types.toml
pp doctor
exits 0 "once the measure is declared on externals too, doctor exits 0"
pp show
says "sensitivity  critical  what signs a release" \
	"and show prints the level under the node that stands at it"

say "VI. a key one letter from the measure's name is read, with a warning"

write notes/.pile/pile.toml 'version = "gitpile/1"

[pile]
sensitivty = "high"
'
pp doctor
exits 0 "doctor exits 0: the key may be one of the pile's own, so nothing is refused"
says "warning   :/notes/.pile/pile.toml:4:1" "but it warns, at the key"
says "sensitivty is one letter from sensitivity, a declared property on a pile" \
	"that the key is one letter from the measure's name"
says "If sensitivity is meant, rename the key to it" "and says to rename it if the measure was meant"
says "If sensitivty is a key of its own, leave it as it is" "or to leave it if it was not"
ask doctor --format json
field '.result.piles[] | select(.name == "notes") | .warnings[0].code' "near-property" \
	"the finding's code is near-property"
pp show @notes
says "sensitivty high" "show prints it as a key of its own, at no level"
write notes/.pile/pile.toml 'version = "gitpile/1"

[pile]
sensitivity = "high"
'
pp doctor
lacks "warning" "with the key spelled as the measure, the warning is gone"
commit "Declare sensitivity, and where each pile stands"

verdict
