//! Declared properties: `show` prints what an aux pile declares and what a
//! pile, a node and a link give, each value with what it means, `doctor`
//! reports a value that is none of the property's, and `query` reads the
//! rank a level stands at.

use serde_json::json;

use crate::aux::located;
use crate::harness::*;

const TYPES: &str = r#"version = "gitpile/1"

[[node-types]]
name = "external"
title = "something outside the repository that a pile relies on"

[[edge-types]]
name = "uses"
title = "one pile calls the code of another"
source = ["pile"]
target = ["pile", "external"]

[[properties]]
name = "sensitivity"
on = ["pile", "external"]
title = "how careful a change has to be"
levels = [
  { name = "low", means = "drafts and experiments" },
  { name = "medium", means = "what the people working here rely on" },
  { name = "high", means = "what reaches whoever uses what is built here" },
]

[[properties]]
name = "audience"
on = ["pile", "uses"]
one-of = [
  { name = "users", means = "whoever installs what is built here" },
  { name = "authors", means = "whoever works in the repository" },
]
"#;

const LIB: &str = r#"version = "gitpile/1"

[pile]
sensitivity = "high"
audience = ["users", "authors"]
owner = "the parser team"

[[nodes]]
type = "external"
name = "git"
title = "the git binary"
sensitivity = "medium"

[[edges]]
type = "uses"
target = "external:git"
title = "runs"
audience = "authors"
"#;

/// `/` (@top), `/lib` (@lib) and the aux pile `/words` (@words), which
/// declares the measure `sensitivity` and the one-of property `audience`.
/// /lib gives both, declares an external that gives one, and writes a link
/// that gives the other. Committed.
fn with_properties() -> Repo {
    let r = Repo::new();
    r.declare(".", "a", "top");
    r.intent(".", "The whole repository.\n");
    r.declare("lib", "b", "lib");
    r.intent("lib", "The parser.\n");
    std::fs::create_dir_all(r.path().join("words")).unwrap();
    r.answered_in(
        "words",
        &[],
        &[
            "init",
            "--set",
            "name=words",
            "--set",
            "kind=auxiliary-gitpile",
        ],
    );
    r.intent("words", "The words this repository uses.\n");
    r.write("words/.pile/types.toml", TYPES);
    r.write("lib/.pile/lib.toml", LIB);
    r.commit("declared properties");
    r
}

#[test]
fn a_repository_whose_values_are_each_one_of_its_property_s_is_well() {
    let r = with_properties();
    let a = r.answered(&[], &["doctor", "--format", "json"]);
    assert_eq!(a.code, 0, "{}", a.stdout);
    assert_eq!(located(&a.json()), Vec::<String>::new());
}

#[test]
fn show_lists_the_properties_an_aux_pile_declares_each_with_its_values() {
    let r = with_properties();
    contains!(
        r.stdout(&["show", "@words"]),
        "   properties audience     one-of  on pile,uses\n",
        "                 users    whoever installs what is built here\n",
        "                 authors  whoever works in the repository\n",
        "              sensitivity  levels  on external,pile  how careful a change has to be\n",
        "                 low     drafts and experiments\n",
        "                 medium  what the people working here rely on\n",
        "                 high    what reaches whoever uses what is built here\n"
    );
    let v = r.result(&["show", "@words"]);
    // A declared property is not a type a node or a link is of.
    assert_eq!(v["types"].as_array().unwrap().len(), 2);
    assert_eq!(
        v["properties"],
        json!([
            {
                "name": "audience",
                "kind": "one-of",
                "on": ["pile", "uses"],
                "title": null,
                "description": null,
                "values": [
                    {"name": "users", "rank": 1, "means": "whoever installs what is built here"},
                    {"name": "authors", "rank": 2, "means": "whoever works in the repository"},
                ],
                "at": ":/words/.pile/types.toml:23:1",
            },
            {
                "name": "sensitivity",
                "kind": "levels",
                "on": ["external", "pile"],
                "title": "how careful a change has to be",
                "description": null,
                "values": [
                    {"name": "low", "rank": 1, "means": "drafts and experiments"},
                    {
                        "name": "medium",
                        "rank": 2,
                        "means": "what the people working here rely on",
                    },
                    {
                        "name": "high",
                        "rank": 3,
                        "means": "what reaches whoever uses what is built here",
                    },
                ],
                "at": ":/words/.pile/types.toml:13:1",
            },
        ])
    );
}

#[test]
fn show_prints_what_a_pile_a_node_and_a_link_give_with_what_each_value_means() {
    let r = with_properties();
    contains!(
        r.stdout(&["show", "@lib"]),
        "   audience  users    whoever installs what is built here\n",
        "             authors  whoever works in the repository\n",
        // A key nobody declares is printed as it was before.
        "   owner     the parser team\n",
        "   sensitivity high  what reaches whoever uses what is built here\n",
        "   nodes     external:git  the git binary\n",
        "                  sensitivity  medium  what the people working here rely on\n",
        "   links     -> uses  external:git  runs\n",
        "                  audience  authors  whoever works in the repository\n"
    );
    let v = r.result(&["show", "@lib"]);
    let users = json!({
        "name": "users", "rank": 1, "means": "whoever installs what is built here",
    });
    let authors = json!({
        "name": "authors", "rank": 2, "means": "whoever works in the repository",
    });
    // values holds every key the pile gives, as it did, and declared says
    // of the declared ones what each value is.
    assert_eq!(
        v["values"],
        json!({
            "audience": ["authors", "users"],
            "owner": ["the parser team"],
            "sensitivity": ["high"],
        })
    );
    assert_eq!(
        v["declared"],
        json!({
            "audience": {"kind": "one-of", "values": [users, authors.clone()]},
            "sensitivity": {"kind": "levels", "values": [{
                "name": "high",
                "rank": 3,
                "means": "what reaches whoever uses what is built here",
            }]},
        })
    );
    assert_eq!(
        v["nodes"][0]["declared"],
        json!({"sensitivity": {"kind": "levels", "values": [{
            "name": "medium",
            "rank": 2,
            "means": "what the people working here rely on",
        }]}})
    );
    assert_eq!(v["links"][0]["values"], json!({"audience": ["authors"]}));
    assert_eq!(
        v["links"][0]["declared"],
        json!({"audience": {"kind": "one-of", "values": [authors]}})
    );
}

#[test]
fn doctor_reports_a_value_that_is_none_of_the_property_s_and_show_leaves_it_out() {
    let r = with_properties();
    r.write(
        "lib/.pile/lib.toml",
        &LIB.replace("sensitivity = \"high\"", "sensitivity = \"hgih\""),
    );
    let a = r.answered(&[], &["doctor", "--format", "json"]);
    assert_eq!(a.code, 1, "{}", a.stdout);
    assert_eq!(
        located(&a.json()),
        ["unknown-value :/lib/.pile/lib.toml:4:15"]
    );
    contains!(
        r.answered(&[], &["doctor", "--format", "text"]).stdout,
        "   problem   :/lib/.pile/lib.toml:4:15: sensitivity is \"hgih\", and its levels are \
         low, medium and high. Write one of its levels, or add hgih to sensitivity where it is \
         declared (pile guide properties)\n"
    );
    let v = r.result(&["show", "@lib"]);
    assert_eq!(v["values"]["sensitivity"], json!(null));
    assert_eq!(v["declared"]["sensitivity"], json!(null));
}

#[test]
fn doctor_reports_a_declared_property_where_its_on_does_not_list_and_a_value_of_the_wrong_form() {
    let r = with_properties();
    r.write(
        "lib/.pile/lib.toml",
        &LIB.replace(
            "sensitivity = \"high\"",
            "sensitivity = [\"low\", \"high\"]",
        )
        .replace("sensitivity = \"medium\"", "audience = \"users\"")
        .replace("audience = \"authors\"", "audience = 3"),
    );
    let a = r.answered(&[], &["doctor", "--format", "json"]);
    assert_eq!(a.code, 1, "{}", a.stdout);
    assert_eq!(
        located(&a.json()),
        [
            // A list where levels are declared.
            "wrong-value :/lib/.pile/lib.toml:4:15",
            // audience is on pile and uses, and this is an external.
            "wrong-on :/lib/.pile/lib.toml:12:1",
            // Not text.
            "wrong-value :/lib/.pile/lib.toml:18:12",
        ]
    );
    // The node and the link are still read, without the value.
    let v = r.result(&["show", "@lib"]);
    assert_eq!(v["nodes"][0]["declared"], json!({}));
    assert_eq!(v["links"][0]["declared"], json!({}));
}

#[test]
fn doctor_refuses_a_property_named_one_letter_from_a_key_a_table_takes_and_an_empty_on() {
    let r = with_properties();
    r.write(
        "words/.pile/types.toml",
        &format!(
            "{TYPES}\n[[properties]]\nname = \"targets\"\non = [\"uses\"]\n\
             one-of = [{{ name = \"one\", means = \"a single target\" }}]\n\n\
             [[properties]]\nname = \"tier\"\non = []\n\
             one-of = [{{ name = \"paid\", means = \"it is billed\" }}]\n"
        ),
    );
    let a = r.answered(&[], &["doctor", "--format", "json"]);
    assert_eq!(a.code, 1, "{}", a.stdout);
    assert_eq!(
        located(&a.json()),
        [
            "reserved-name :/words/.pile/types.toml:32:8",
            "wrong-value :/words/.pile/types.toml:38:6"
        ]
    );
    contains!(
        r.answered(&[], &["doctor", "--format", "text"]).stdout,
        "   problem   :/words/.pile/types.toml:32:8: targets is one letter from target, a key \
         the format gives, so where it is written it could not be told from target misspelled. \
         Give the declared property a name further from target\n",
        "   problem   :/words/.pile/types.toml:38:6: on is an empty list, and a declared \
         property is on at least one thing: pile, a node type or an edge type. "
    );
    // Neither exists, and what does is declared as before.
    let words = r.result(&["show", "@words"]);
    assert_eq!(words["properties"].as_array().unwrap().len(), 2);
}

#[test]
fn doctor_reports_a_mistake_in_a_properties_table_and_its_name_is_a_key_of_its_own_again() {
    let r = with_properties();
    r.write(
        "words/.pile/types.toml",
        &TYPES.replace(
            "  { name = \"low\", means = \"drafts and experiments\" },\n",
            "  { name = \"low\" },\n",
        ),
    );
    r.write(
        "lib/.pile/lib.toml",
        &LIB.replace("sensitivity = \"high\"", "sensitivity = \"hgih\""),
    );
    let a = r.answered(&[], &["doctor", "--format", "json"]);
    assert_eq!(a.code, 1, "{}", a.stdout);
    // One mistake is one finding: nothing is said of the value, which no
    // property checks while the table has a mistake.
    assert_eq!(
        located(&a.json()),
        ["missing-key :/words/.pile/types.toml:18:3"]
    );
    let v = r.result(&["show", "@lib"]);
    assert_eq!(v["values"]["sensitivity"], json!(["hgih"]));
    assert_eq!(v["declared"]["sensitivity"], json!(null));
    let words = r.result(&["show", "@words"]);
    assert_eq!(words["properties"].as_array().unwrap().len(), 1);
}

#[test]
fn a_properties_table_in_a_pile_that_is_not_an_aux_pile_declares_nothing() {
    let r = with_properties();
    r.write(
        "lib/.pile/more.toml",
        "version = \"gitpile/1\"\n[[properties]]\nname = \"tier\"\non = [\"pile\"]\n\
         one-of = [{ name = \"paid\", means = \"it is billed\" }]\n",
    );
    let a = r.answered(&[], &["doctor", "--format", "json"]);
    assert_eq!(a.code, 1, "{}", a.stdout);
    assert_eq!(
        located(&a.json()),
        ["types-outside-aux :/lib/.pile/more.toml:2:1"]
    );
}

#[test]
fn a_query_reads_the_level_each_pile_stands_at_by_its_rank() {
    let r = with_properties();
    r.write(
        ".pile/pile.toml",
        "version = \"gitpile/1\"\n[pile]\nsensitivity = \"low\"\n",
    );
    let program = "stands_at(N, M, R) :- type_prop(M, kind, levels), prop(N, M, V), \
                   value(M, V, R, _).\n\
                   ?- stands_at(Node, sensitivity, Rank).";
    let v = r.result(&["query", program]);
    assert_eq!(
        v["answers"][0]["rows"],
        json!([["@lib", 3], ["@top", 1], ["external:git", 2]])
    );
    let v = r.result(&[
        "query",
        "?- value(sensitivity, Level, Rank, Means), Rank > 2.",
    ]);
    assert_eq!(
        v["answers"][0]["rows"],
        json!([["high", 3, "what reaches whoever uses what is built here"]])
    );
    let v = r.result(&["query", "?- allows(Property, on, uses)."]);
    assert_eq!(v["answers"][0]["rows"], json!([["audience"]]));
}

#[test]
fn doctor_s_help_lists_the_codes_of_a_declared_property() {
    let r = Repo::new();
    contains!(
        r.stdout(&["doctor", "--help"]),
        "unknown-value            not one of the declared property's values\n",
        "wrong-on                 a declared property on what its on does not list\n",
        "still exits 0:\n",
        "near-property            a key of its own one letter from a declared property's\n"
    );
}

#[test]
fn doctor_warns_of_a_key_one_letter_from_a_declared_property_and_still_reads_it() {
    let r = with_properties();
    r.write(
        "lib/.pile/lib.toml",
        &LIB.replace("sensitivity = \"high\"", "sensitivty = \"high\""),
    );
    // A warning, at the key. The far key, owner, is no finding, and doctor
    // exits 0.
    let a = r.answered(&[], &["doctor", "--format", "json"]);
    assert_eq!(a.code, 0, "{}", a.stdout);
    let v = a.json();
    assert_eq!(located(&v), ["near-property :/lib/.pile/lib.toml:4:1"]);
    assert_eq!(
        v["result"]["total"],
        json!({
            "piles": 3, "declaring_none": 0, "needing_attention": 0,
            "problems": 0, "warnings": 1, "notes": 0,
        })
    );
    let text = r.answered(&[], &["doctor", "--format", "text"]);
    assert_eq!(text.code, 0, "{}", text.stdout);
    contains!(
        text.stdout,
        "   warning   :/lib/.pile/lib.toml:4:1: sensitivty is one letter from sensitivity, a \
         declared property on a pile. It is read as a key of its own, so nothing holds what it \
         gives to the values of sensitivity. If sensitivity is meant, rename the key to it. If \
         sensitivty is a key of its own, leave it as it is\n",
        "3 piles, nothing wrong: 1 warning\n"
    );
    // The key is read as any key of its own: a value, and no level.
    let v = r.result(&["show", "@lib"]);
    assert_eq!(v["values"]["sensitivty"], json!(["high"]));
    assert_eq!(v["values"]["owner"], json!(["the parser team"]));
    assert_eq!(v["declared"]["sensitivity"], json!(null));
    assert_eq!(v["declared"]["sensitivty"], json!(null));
    contains!(
        r.stdout(&["query", "?- prop(@lib, sensitivty, Value)."]),
        "high"
    );
}

#[test]
fn the_guide_carries_the_page_properties_and_its_start_page_lists_it() {
    let r = Repo::new();
    contains!(
        r.stdout(&["guide", "properties"]),
        "[[properties]]",
        "name = \"sensitivity\"",
        "`pile` declares none"
    );
    contains!(r.stdout(&["guide"]), "- `pile guide properties`: ");
}

#[test]
fn a_repository_that_declares_no_property_is_shown_as_it_was_before_there_were_any() {
    // A key named as another repository's measure is a key of its own here,
    // whatever it gives: doctor says nothing, and show prints it on a line.
    let r = Repo::new();
    r.declare(".", "a", "top");
    r.intent(".", "The whole repository.\n");
    r.write(
        ".pile/pile.toml",
        "version = \"gitpile/1\"\n[pile]\nsensitivity = \"hgih\"\nlabels = [\"core\", \"docs\"]\n",
    );
    r.commit("a pile");
    let a = r.answered(&[], &["doctor", "--format", "json"]);
    assert_eq!(a.code, 0, "{}", a.stdout);
    assert_eq!(located(&a.json()), Vec::<String>::new());
    contains!(
        r.stdout(&["show"]),
        "   labels    core, docs\n",
        "   sensitivity hgih\n"
    );
    let v = r.result(&["show"]);
    assert_eq!(
        v["values"],
        json!({"labels": ["core", "docs"], "sensitivity": ["hgih"]})
    );
    assert_eq!(v["declared"], json!({}));
    assert_eq!(v["properties"], json!([]));
}
