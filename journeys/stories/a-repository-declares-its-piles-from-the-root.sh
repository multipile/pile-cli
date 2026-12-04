#!/usr/bin/env bash
# A team wants no .pile/ in its service directories, so it declares two
# piles centrally, from .pile/piles/ at the top, and keeps one in the tree.
# list and show read the three as one tree. Then somebody runs pile init in
# a directory that is declared centrally already, and is refused, so they
# write a config there by hand: doctor names the path declared twice, and
# every other command refuses until they undo it. Last, billing's directory
# moves, and set in-repo-path points the pile at it. Then posts' directory
# is moved with git mv, and doctor reports path-moved with the set that
# points the pile at where git saw it go. They run it, and doctor passes.
# Last, they move posts into the tree, as the guide says.
#
# init --central needs a name, which is its home's folder, and writes the
# directory's path as its in-repo-path. A central pile is the same pile an
# in-tree one is, and list and show say where its home is. A path is one
# pile's: doctor reports path-claimed-twice, and every command but doctor
# refuses with it. set in-repo-path refuses a file, and says when nothing
# is under the path yet, which doctor reports as path-gone. A directory
# git moved is path-moved, and its fix is the set to run, or a move of the
# pile into the tree, which pile guide gitpile-layouts says. A file beside
# the central homes is an unread file in no pile. (pile init --help, pile list --help, pile show --help,
# pile doctor --help, pile set --help, pile guide gitpile-layouts)
. "$JOURNEY_LIB"

repo
write README.md 'The shop.
'
write services/billing/pay.rs 'fn pay() {}
'
write services/posts/post.rs 'fn post() {}
'
write web/index.html '<p>shop</p>
'
pp init --set name=shop
explain . 'The shop: its services and its web pages.'

say "I. two piles are declared centrally, and one in the tree"

within services/billing refuses init --central
exits 2 "a central pile needs a name, since its home's folder is its name"
says "--set name=<name>" "and the refusal says how to give one"
within services/billing pp init --central --set name=billing
says "home      :/.pile/piles/billing, central" "init --central says the home it wrote, at the top"
lacks "services/billing/.pile" "and writes no .pile/ in the directory"
within services/posts pp init --central --set name=posts --format json
field .result.home :/.pile/piles/posts "its result names the home"
field .result.layout central "and its layout"
same "$(grep -c '^in-repo-path = services/posts$' .pile/piles/posts/config)" 1 \
	"the config says the directory it covers, from the top, without :/"
same "$(grep -c '^name' .pile/piles/posts/config)" 0 "and has no name line, which its folder is"
within web pp init --set name=web
write .pile/piles/billing/intent.md 'The billing service: payments and invoices.

Read this pile to find out how a payment is taken. Change it when that does.
'
write .pile/piles/posts/intent.md 'The posts service: what is written, and kept.

Read this pile to find out how a post is kept. Change it when that does.
'
explain web 'The web pages.'
commit "Declare the shop's piles"
pp doctor
says "4 piles, nothing wrong" "doctor finds nothing wrong with piles of both layouts"

say "II. list and show read them as one tree"

pp list --tree
says "├── @billing  services/billing" "a central pile is mounted where its directory is"
says "home :/.pile/piles/billing" "and list says where its home is"
pp list --format json
field '.result.piles[] | select(.name == "web") | .layout' in-tree "an in-tree pile says it is one"
field '.result.piles[] | select(.name == "posts") | .home' :/.pile/piles/posts "and a central one its home"
pp show @billing
says "   parent    @shop  :/  " "a central pile sits in the pile above its directory"
says "   home      :/.pile/piles/billing, central" "show says its home and its layout"
says "The billing service: payments and invoices." "and prints its intent, read from its home"
pp which services/billing/pay.rs
says "@billing  :/services/billing  " "a file in its directory is in it"
refuses set name payments @billing
says "git mv .pile/piles/billing .pile/piles/payments" "renaming it is a move of its home, and set says the move"

say "III. somebody declares a central pile's directory in the tree too"

within services/posts refuses init
says ":/services/posts is a pile already" "init refuses a directory declared centrally"
# Written by hand, which is how it happens.
pp id
write services/posts/.pile/config "kind = gitpile
version = 1
id = $stdout
"
explain services/posts 'The posts, again.'
refuses doctor --format json
field -c '[.result.piles[] | select(.path == ":/services/posts") | .problems[].code]' \
	'["path-claimed-twice","path-claimed-twice"]' "doctor reports the directory declared twice, in each home"
refuses doctor
says ":/services/posts is declared by :/services/posts/.pile too" "and names the other home"
says "To keep this one, rm -r services/posts/.pile." "and how to remove it, with rm since git has none of it"
refuses list --format json
field .error.code path-claimed-twice "list refuses while a path is declared twice"
refuses list
says ":/services/posts is declared twice, by " "and says which path"

say "IV. they undo it, and doctor passes"

rm -r services/posts/.pile
pp doctor
says "4 piles, nothing wrong" "with one declaration left, doctor exits 0"
pp list
says "@posts" "and list reads the piles again"

say "V. billing's directory moves, and its in-repo-path follows"

refuses set in-repo-path services/billing/pay.rs @billing
exits 2 "set refuses a path that is a file"
says ":/services/billing/pay.rs is a file, and a pile covers a directory" "and says a pile covers a directory"
pp set in-repo-path services/payments @billing
says "note: git sees no file under :/services/payments yet" "a path with nothing under it yet is written, and set says so"
refuses doctor
says "git sees no file under :/services/payments" "doctor reports path-gone until the directory is there"
git mv services/billing services/payments
pp doctor
says "4 piles, nothing wrong" "once it is moved, doctor exits 0"
write .pile/piles/README 'The central piles of the shop.
'
pp doctor
says "in no pile" "a file beside the central homes is in no pile"
says "note      :/.pile/piles/README: pile does not read this file" "and is an unread file"
rm .pile/piles/README
commit "Move billing to services/payments"

say "VI. posts' directory moves, and doctor says where it went"

git mv services/posts services/blog
refuses doctor --format json
field -c '[.result.piles[] | select(.name == "posts") | .problems[].code]' '["path-moved"]' \
	"doctor reports a central pile whose directory git moved"
refuses doctor
says "git saw the folder move to :/services/blog" "and says where git saw it go"
says "pile set in-repo-path services/blog @posts" "its fix is the set that points the pile there"
says "Or move the pile into the tree, into services/blog/.pile." "and moving the pile into the tree is the other"
pp set in-repo-path services/blog @posts
pp doctor
says "4 piles, nothing wrong" "once the pile names the new directory, doctor exits 0"
commit "Move posts to services/blog"

say "VII. they move posts into the tree, as pile guide gitpile-layouts says"

pp guide gitpile-layouts
says "git mv .pile/piles/billing services/billing/.pile" "the guide gives the move from central to the tree"
git mv .pile/piles/posts services/blog/.pile
refuses doctor
says "in-repo-path is a key of a central pile's config" "until the config is edited, doctor names the key out of place"
grep -v '^in-repo-path' services/blog/.pile/config >config.tmp
printf 'name = posts\n' >>config.tmp
mv config.tmp services/blog/.pile/config
pp doctor
says "the config is in the last commit and gone from the working copy" "doctor notes the home the pile left"
pp show @posts
says "@posts  :/services/blog  " "the same pile, by its name, is in the tree now"
lacks "home      :/.pile/piles/posts" "and its home is no longer central"
commit "Move posts into the tree"
pp doctor
says "4 piles, nothing wrong" "committed, doctor exits 0 with nothing to note"

verdict
