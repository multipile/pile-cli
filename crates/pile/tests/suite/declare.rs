//! `pile init`, `pile set` and `pile id`: the commands that declare a pile
//! and write its config.

use serde_json::json;

use crate::harness::*;
use crate::piles::nested;

#[test]
fn init_writes_a_config_and_an_intent_that_asks_why() {
    let r = Repo::new();
    std::fs::create_dir_all(r.path().join("packages/lib")).unwrap();
    let out = r.answered_in("packages/lib", &[], &["init"]).stdout;
    contains!(
        out,
        "pile      :/packages/lib\nid        ",
        ":/packages/lib/.pile is new, and should be committed",
        "it has no name yet:\n  pile set name lib :/packages/lib   gives it a name to be typed and shown by\n"
    );
    let config = r.read("packages/lib/.pile/config");
    assert!(config.starts_with("# What this subtree is."), "{config}");
    contains!(config, "kind = gitpile\nversion = 1\nid = ");
    let intent = r.read("packages/lib/.pile/intent.md");
    assert!(
        intent.starts_with("<!--\n"),
        "the intent has no heading: {intent}"
    );
    let v = r.result(&["show", ":/packages/lib"]);
    assert_eq!(v["id"].as_str().unwrap().len(), 32);
    // A question has no headline.
    assert_eq!(
        r.result(&["which", "packages/lib"])["piles"][0]["intent"],
        serde_json::Value::Null
    );
}

#[test]
fn init_declares_the_directory_it_runs_in_and_says_which_pile_it_was_in() {
    let r = nested();
    std::fs::create_dir_all(r.path().join("lib/core")).unwrap();
    let v = r.result_in("lib/core", &["init", "--set", "name=core"]);
    assert_eq!(v["path"], ":/lib/core");
    assert_eq!(v["name"], "core");
    assert_eq!(v["inside"], ":/lib");
    assert_eq!(v["to_commit"][0]["path"], ":/lib/core/.pile");
    assert_eq!(r.result(&["show", "@core"])["parent"]["path"], ":/lib");
    let again = r.refused_in("lib/core", &["init", "--set", "name=core2"], 1);
    assert_eq!(again["error"]["code"], "already-a-pile");
    assert_eq!(again["next"][0]["command"], "pile show :/lib/core");
}

#[test]
fn init_works_in_a_repository_with_no_commit_and_leaves_an_intent_alone() {
    let r = Repo::empty();
    r.intent(".", "Already said.\n");
    let v = r.result(&["init"]);
    assert_eq!(v["path"], ":/");
    assert_eq!(v["inside"], serde_json::Value::Null);
    assert_eq!(v["to_commit"][0]["path"], ":/.pile");
    assert_eq!(r.read(".pile/intent.md"), "Already said.\n");
}

/// A repository whose .gitignore ignores every `db`, with a file in one.
fn ignoring() -> Repo {
    let r = Repo::new();
    r.declare(".", "a", "top");
    r.intent(".", "The top.\n");
    r.write(".gitignore", "# local data\ndb/\n");
    r.commit("Ignore the databases");
    r.write("app/db/schema.sql", "create table t (a int);\n");
    r
}

#[test]
fn init_in_an_ignored_directory_warns_and_its_fix_brings_the_pile_to_the_list() {
    let r = ignoring();
    let a = r.answered_in("app/db", &[], &["init", "--set", "name=db"]);
    assert_eq!((a.code, a.stderr.as_str()), (0, ""));
    contains!(
        a.stdout,
        "\nwarning: git ignores :/app/db/.pile,\nby the rule \"db/\", at :/.gitignore:2.\n\
         pile will not see this pile, in pile list, pile doctor or anywhere\n\
         else, until git tracks it. To have git track it:\n  \
         git add -f :/app/db/.pile\n"
    );
    assert!(!r.stdout(&["list"]).contains("@db"));

    // The command it prints works from the directory it was printed in.
    let out = command("git", &r.path().join("app/db"))
        .args(["add", "-f", ":/app/db/.pile"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    contains!(r.stdout(&["list"]), "@db   :/app/db");
    let v = r.refused(&["doctor"], 1);
    assert_eq!(
        v["result"]["piles"][1]["problems"][0]["code"],
        "intent-unanswered"
    );
}

#[test]
fn init_says_in_json_which_rule_ignores_the_home_and_offers_the_fix_first() {
    let r = ignoring();
    let args = ["init", "--format", "json"];
    let v = r.answered_in("app/db", &[], &args).json();
    assert_eq!(v["ok"], true);
    assert_eq!(
        v["result"]["ignored"],
        json!({"rule": "db/", "file": ":/.gitignore", "line": 2, "pile_seen": false})
    );
    assert_eq!(v["next"][0]["command"], "git add -f :/app/db/.pile");
    assert_eq!(v["next"][1]["command"], "pile set name db :/app/db");

    // Run again, it is a pile already, and the refusal says why no list has it.
    let again = r.refused_in("app/db", &["init"], 1);
    assert_eq!(again["error"]["code"], "already-a-pile");
    contains!(
        again["error"]["message"].as_str().unwrap(),
        "declared in :/app/db/.pile already",
        "git ignores it by the rule \"db/\", at :/.gitignore:2"
    );
    assert_eq!(again["next"][0]["command"], "git add -f :/app/db/.pile");
}

#[test]
fn init_names_a_rule_from_outside_the_repository_and_quotes_an_odd_path() {
    let r = Repo::new();
    let elsewhere = outside();
    let rules = elsewhere.path().join("ignore");
    std::fs::write(&rules, "my notes/\n").unwrap();
    r.git(&["config", "core.excludesFile", rules.to_str().unwrap()]);
    r.write("my notes/a", "a\n");
    let v = r.answered_in("my notes", &[], &["init", "--format", "json"]);
    let v = v.json();
    assert_eq!(v["result"]["ignored"]["file"], rules.to_str().unwrap());
    assert_eq!(v["next"][0]["command"], "git add -f ':/my notes/.pile'");
}

#[test]
fn init_says_when_only_the_intent_is_ignored() {
    let r = Repo::new();
    r.write(".gitignore", "*.md\n");
    r.write("lib/a", "a\n");
    let a = r.answered_in("lib", &[], &["init", "--set", "name=lib"]);
    contains!(
        a.stdout,
        "by the rule \"*.md\", at :/.gitignore:1.\n\
         pile sees the pile, and will not see its intent until git tracks it."
    );
    contains!(r.stdout(&["list"]), "@lib");
}

#[test]
fn init_says_nothing_of_ignoring_where_no_rule_ignores_the_home() {
    let r = ignoring();
    // A rule for what is in the directory is not one for its home, and a
    // rule that takes a path back ignores nothing.
    r.write("app/web/.gitignore", "dist/\n*.log\n");
    r.write("app/web/a.js", "a\n");
    let a = r.answered_in("app/web", &[], &["init", "--set", "name=web"]);
    assert_eq!(a.code, 0);
    assert!(!a.stdout.contains("ignore"), "{}", a.stdout);
    contains!(r.stdout(&["list"]), "@web");
    r.write("kept/.gitignore", ".pile/\n!.pile/\n");
    let v = r.answered_in("kept", &[], &["init", "--format", "json"]);
    let v = v.json();
    assert_eq!(v["result"]["ignored"], serde_json::Value::Null);
    assert_eq!(v["next"][0]["command"], "pile set name kept :/kept");
}

#[test]
fn init_takes_no_path() {
    let r = nested();
    std::fs::create_dir_all(r.path().join("x")).unwrap();
    for arg in ["x", ".", ":/x", "@lib"] {
        let v = r.refused(&["init", arg], 2);
        assert_eq!(v["error"]["code"], "usage", "{arg}");
        contains!(
            v["error"]["message"].as_str().unwrap(),
            "pile init declares the directory you are in, and takes no path"
        );
    }
    assert!(!r.path().join("x/.pile").exists());
}

#[test]
fn init_refuses_what_it_cannot_declare() {
    let r = nested();
    std::fs::create_dir_all(r.path().join("x")).unwrap();
    for (args, code, exit) in [
        (&["init"][..], "already-a-pile", 1),
        (&["init", "--set", "name"], "malformed-set", 2),
        (
            &["init", "--set", "name=a", "--set", "name=b"],
            "key-given-twice",
            2,
        ),
        (&["init", "--set", "colour=red"], "unknown-key", 2),
        (&["init", "--set", "id=x"], "not-settable", 2),
        (&["init", "--set", "name=Bad"], "invalid-value", 2),
        (&["init", "--set", "kind=other"], "invalid-value", 2),
        (&["init", "--set", "version=2"], "not-settable", 2),
        (&["init", "--set", "name=lib"], "name-taken", 1),
    ] {
        let dir = if code == "already-a-pile" { "lib" } else { "x" };
        let v = r.refused_in(dir, args, exit);
        assert_eq!(v["error"]["code"], code, "{args:?}");
    }
    assert!(!r.path().join("x/.pile").exists());
}

#[test]
fn set_rewrites_the_name_line_and_leaves_every_other_line_alone() {
    let r = nested();
    let config = format!(
        "# mine\nkind = gitpile\nversion = 1\nid = {}\n\n# end\n",
        id_of("c")
    );
    r.write("lib/sub/.pile/config", &config);
    let out = r.stdout(&["set", "name", "sub", ":/lib/sub"]);
    contains!(
        out,
        "@sub  :/lib/sub  cccccccc\n",
        "lib/sub/.pile/config is changed, and should be committed"
    );
    assert_eq!(
        r.read("lib/sub/.pile/config"),
        config.replace("\n\n# end", "\nname = sub\n\n# end")
    );
    let again = r.result(&["set", "name", "sub", "@sub"]);
    assert_eq!(
        (again["written"].clone(), again["to_commit"].clone()),
        (json!(false), json!([]))
    );
    let renamed = r.result(&["set", "name", "deep", "@sub"]);
    assert_eq!(
        (renamed["was"].clone(), renamed["value"].clone()),
        (json!("sub"), json!("deep"))
    );
    r.result(&["set", "--forget", "name", "@deep"]);
    assert_eq!(r.read("lib/sub/.pile/config"), config);
}

#[test]
fn set_with_no_pile_named_sets_the_pile_it_runs_in() {
    let r = nested();
    let a = r.answered_in("lib/sub", &[], &["set", "name", "here"]);
    assert_eq!(a.code, 0, "{}", a.stderr);
    contains!(r.read("lib/sub/.pile/config"), "name = here\n");
}

#[test]
fn set_refuses_a_key_it_does_not_write_and_a_name_it_cannot_take() {
    let r = nested();
    for (args, code, exit) in [
        (&["set", "colour", "red"][..], "unknown-key", 2),
        (&["set", "alias", "x"], "unknown-key", 2),
        (&["set", "id", "x"], "not-settable", 2),
        (&["set", "labels", "x"], "unknown-key", 2),
        (&["set", "name", "Not-A-Name"], "invalid-value", 2),
        (&["set", "name", "v2", "@lib"], "name-taken", 1),
        (&["set"], "usage", 2),
        (&["set", "name"], "usage", 2),
    ] {
        let v = r.refused(args, exit);
        assert_eq!(v["error"]["code"], code, "{args:?}");
    }
    let labels = r.refused(&["set", "labels", "core"], 2);
    contains!(
        labels["error"]["message"].as_str().unwrap(),
        "\"labels\" is not a key set writes. The keys set writes are name and in-repo-path"
    );
}

#[test]
fn set_leaves_a_config_it_cannot_read_as_it_is() {
    let r = nested();
    let with = format!(
        "kind = gitpile\nversion = 1\nid = {}\nname = lib\nlabels = core\n",
        id_of("b")
    );
    r.write("lib/.pile/config", &with);
    let v = r.refused(&["set", "name", "parser", "lib"], 1);
    assert_eq!(v["error"]["code"], "unreadable-config");
    contains!(
        v["error"]["message"].as_str().unwrap(),
        "line 5 names \"labels\", and a config holds only kind, version, id and name"
    );
    assert_eq!(r.read("lib/.pile/config"), with);
}

#[test]
fn id_prints_a_fresh_id_alone_in_every_format_and_needs_no_repository() {
    let dir = outside();
    let a = answered(dir.path(), &[], &["id", "--format", "json"]);
    assert_eq!(a.code, 0);
    let id = a.stdout.trim_end();
    assert_eq!(id.len(), 32);
    assert!(
        id.chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    );
    let b = answered(dir.path(), &[], &["id"]);
    assert_ne!(b.stdout, a.stdout);
}
