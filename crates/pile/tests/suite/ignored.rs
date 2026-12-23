//! `pile doctor` on declarations that are on disk and that git ignores: which
//! it names, and which it leaves alone.

use serde_json::{Value, json};

use crate::harness::*;

/// A top pile, and a `.gitignore` that ignores every `db`.
fn ignoring() -> Repo {
    let r = Repo::new();
    r.write(".gitignore", "# local data\ndb/\n");
    r.declare(".", "a", "top");
    r.intent(".", "The whole repository.\n");
    r.commit("declare");
    r
}

/// The report, whatever doctor exits with.
fn report(r: &Repo) -> (i32, Value) {
    let a = r.answered(&[], &["doctor", "--format", "json"]);
    (a.code, a.json()["result"].clone())
}

/// Every finding of the report, as its severity, its code and its file.
fn all(v: &Value) -> Vec<(String, String, String)> {
    let word = |f: &Value, key: &str| f[key].as_str().unwrap().to_string();
    let mut out = Vec::new();
    for row in v["piles"].as_array().unwrap() {
        for severity in ["problems", "warnings", "notes"] {
            for f in row[severity].as_array().unwrap() {
                out.push((severity.to_string(), word(f, "code"), word(f, "file")));
            }
        }
    }
    for f in v["in_no_pile"].as_array().unwrap() {
        out.push(("in_no_pile".into(), word(f, "code"), word(f, "file")));
    }
    out
}

fn said(list: &[(&str, &str, &str)]) -> Vec<(String, String, String)> {
    (list.iter())
        .map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string()))
        .collect()
}

const LINKS: &str = "version = \"gitpile/1\"\n";

#[test]
fn a_file_ignored_in_a_home_git_sees_is_a_problem_until_git_tracks_it() {
    let r = ignoring();
    r.declare("app/db", "b", "db");
    r.intent("app/db", "The schema.\n");
    r.git(&["add", "-f", "app/db/.pile"]);
    r.commit("the schema");
    assert_eq!(all(&report(&r).1), []);

    r.write("app/db/.pile/links.toml", LINKS);
    r.write("app/db/.pile/types.toml", LINKS);
    r.write("app/db/.pile/diagrams/map.diagram", "");
    // pile reads neither of these, so losing one loses no declaration.
    r.write("app/db/.pile/notes.md", "mine\n");
    r.write("app/db/.pile/diagrams/.map.diagram.swp", "");
    let (code, v) = report(&r);
    assert_eq!(code, 1);
    assert_eq!(
        all(&v),
        said(&[
            (
                "problems",
                "file-ignored",
                ":/app/db/.pile/diagrams/map.diagram"
            ),
            ("problems", "file-ignored", ":/app/db/.pile/links.toml"),
            ("problems", "file-ignored", ":/app/db/.pile/types.toml"),
        ])
    );
    assert_eq!(
        v["piles"][1]["problems"][1],
        json!({
            "code": "file-ignored",
            "file": ":/app/db/.pile/links.toml",
            "line": null,
            "column": null,
            "message": "git ignores this file, by the rule \"db/\", at :/.gitignore:2, so pile \
                        does not see it, and a clone would not have it",
            "fix": "have git track it: git add -f :/app/db/.pile",
        })
    );
    std::fs::remove_file(r.path().join("app/db/.pile/diagrams/map.diagram")).unwrap();
    r.git(&["add", "-f", ":/app/db/.pile"]);
    let codes: Vec<String> = all(&report(&r).1).into_iter().map(|f| f.1).collect();
    assert!(!codes.contains(&"file-ignored".to_string()), "{codes:?}");
}

#[test]
fn an_ignored_intent_or_config_is_reported_in_place_of_a_missing_one() {
    let r = ignoring();
    r.write("lib/.gitignore", "*.md\n");
    r.declare("lib", "b", "lib");
    r.intent("lib", "The parser.\n");
    r.commit("lib");
    let (code, v) = report(&r);
    assert_eq!(code, 1);
    let intent = ("problems", "file-ignored", ":/lib/.pile/intent.md");
    assert_eq!(all(&v), said(&[intent]));

    // git sees the intent, and not the config beside it.
    r.write("lib/.gitignore", "");
    r.git(&["add", "lib"]);
    r.git(&["rm", "-q", "--cached", "lib/.pile/config"]);
    r.write("lib/.gitignore", "config\n");
    r.commit("lib again");
    let (code, v) = report(&r);
    assert_eq!(code, 1);
    let config = ("problems", "file-ignored", ":/lib/.pile/config");
    assert_eq!(all(&v), said(&[config]));
    contains!(
        v["piles"][1]["problems"][0]["message"].as_str().unwrap(),
        "so pile does not see the pile"
    );
}

#[test]
fn an_ignored_central_home_is_a_problem_and_another_name_is_offered_where_it_helps() {
    let r = ignoring();
    r.write("schema/a.sql", "a\n");
    r.commit("schema");
    let args = ["init", "--central", "--set", "name=db"];
    assert_eq!(r.answered_in("schema", &[], &args).code, 0);
    let (code, v) = report(&r);
    assert_eq!(code, 1);
    let file = ":/.pile/piles/db/config";
    assert_eq!(
        all(&v),
        said(&[("in_no_pile", "central-home-ignored", file)])
    );
    assert_eq!(
        v["in_no_pile"][0]["fix"],
        "have git track it: git add -f :/.pile/piles/db. A name no rule matches lasts longer, \
         since git then sees each file added later too: mv .pile/piles/db .pile/piles/<name>"
    );
    // With that done, git sees the home.
    std::fs::rename(
        r.path().join(".pile/piles/db"),
        r.path().join(".pile/piles/schema"),
    )
    .unwrap();
    contains!(r.stdout(&["list"]), "@schema");

    // A rule that is not about the name is not got round by another.
    r.write(".gitignore", ".pile/piles/\n");
    let (_, v) = report(&r);
    assert_eq!(
        v["in_no_pile"][0]["fix"],
        "have git track it: git add -f :/.pile/piles/schema"
    );

    // In a home git tracks, a file added later is ignored as well.
    r.write(".gitignore", "schema/\n");
    r.git(&["add", "-f", ".pile/piles/schema"]);
    r.write(".pile/piles/schema/links.toml", LINKS);
    let (_, v) = report(&r);
    let found = all(&v);
    let links = (
        "problems",
        "file-ignored",
        ":/.pile/piles/schema/links.toml",
    );
    assert!(found.contains(&said(&[links])[0]), "{found:?}");
    contains!(
        v["piles"].to_string(),
        "git mv .pile/piles/schema .pile/piles/<name>"
    );
}

#[test]
fn an_ignored_home_where_git_sees_files_is_a_warning() {
    let r = ignoring();
    r.write("app/db/schema.sql", "a\n");
    r.git(&["add", "-f", "app/db/schema.sql"]);
    r.commit("schema");
    r.declare("app/db", "b", "db");
    let (code, v) = report(&r);
    assert_eq!(code, 0);
    let file = ":/app/db/.pile/config";
    assert_eq!(all(&v), said(&[("warnings", "home-ignored", file)]));
    assert_eq!(v["piles"][0]["path"], ":/");

    // With no pile at all, the top's own home is still named.
    let r = Repo::new();
    r.write(".gitignore", ".pile/\n");
    r.commit("ignore");
    r.declare(".", "a", "top");
    let (code, v) = report(&r);
    assert_eq!(code, 0);
    let file = ":/.pile/config";
    assert_eq!(all(&v), said(&[("in_no_pile", "home-ignored", file)]));
}

#[test]
fn doctor_leaves_an_ignored_tree_of_copies_alone() {
    let r = ignoring();
    r.write(".gitignore", "node_modules/\nruns/\n");
    r.write("app/a.js", "a\n");
    r.commit("ignore");
    // Packages with piles of their own, a copy of this repository, and one
    // that is a repository itself.
    for (i, dir) in ["app/node_modules/x", "node_modules/y", "runs/copy"]
        .iter()
        .enumerate()
    {
        r.declare(dir, &i.to_string(), "copied");
        r.write(&format!("{dir}/.pile/links.toml"), LINKS);
    }
    r.declare("runs/other", "d", "gone");
    r.git(&["init", "-q", "runs/other"]);
    let (code, v) = report(&r);
    assert_eq!((code, all(&v)), (0, vec![]));

    // A symbolic link into one is not followed.
    std::os::unix::fs::symlink("node_modules/y", r.path().join("y")).unwrap();
    std::os::unix::fs::symlink("../node_modules/y/.pile", r.path().join("app/.pile")).unwrap();
    let a = r.answered(&[], &["doctor", "--format", "json"]);
    assert!(!a.stdout.contains("ignored"), "{}", a.stdout);
}

#[test]
fn a_link_that_finds_no_pile_says_where_git_ignores_one_of_that_name() {
    let r = ignoring();
    let link = |to: &str| {
        format!(
            "version = \"gitpile/1\"\n\n[[edge-types]]\nname = \"needs\"\n\
             title = \"needs\"\nsource = [\"pile\"]\ntarget = [\"pile\"]\n\n\
             [[edges]]\ntype = \"needs\"\ntarget = \"@{to}\"\ntitle = \"needs it\"\n"
        )
    };
    let config = r.read(".pile/config");
    r.write(
        ".pile/config",
        &config.replace("kind = gitpile", "kind = auxiliary-gitpile"),
    );
    r.declare("app/db", "b", "db");
    r.declare("db/deeper/copy", "c", "db");
    let fix = |to: &str| {
        r.write(".pile/links.toml", &link(to));
        let (code, v) = report(&r);
        assert_eq!(code, 1);
        assert_eq!(
            all(&v),
            said(&[("problems", "no-such-name", ":/.pile/links.toml")])
        );
        v["piles"][0]["problems"][0]["fix"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert_eq!(
        fix("db"),
        "a pile of that name is declared in :/app/db/.pile, and pile does not see it, because \
         git ignores it by the rule \"db/\", at :/.gitignore:2. If it is the one meant, have \
         git track it: git add -f :/app/db/.pile"
    );
    contains!(fix("nowhere"), "pile list shows each name");

    // A pile git sees that has no name yet is the likelier one, so the link's
    // fix stays the one that names it.
    r.declare("lib", "d", "");
    r.intent("lib", "The parser.\n");
    r.declare("db/lib", "e", "lib");
    r.write(".pile/links.toml", &link("lib"));
    let (code, v) = report(&r);
    assert_eq!(code, 1);
    assert_eq!(
        v["piles"][0]["problems"][0]["fix"],
        "the pile at :/lib has no name: pile set name lib :/lib gives it this one"
    );
}
