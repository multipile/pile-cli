//! The pile model, built from homes made by hand, as a layout would find
//! them. How a repository's homes are found is tested in crates/layout and
//! in the crate of each layout.

use storage::{Change, ChangeKind, Content, FileKind};

use super::*;
use crate::changes::arrange;

const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const C: &str = "cccccccccccccccccccccccccccccccc";
const D: &str = "dddddddddddddddddddddddddddddddd";

/// The piles declared at these paths, each by its id and name, each home
/// holding its config and nothing else.
fn declared(piles: &[(&str, &str, &str)]) -> Structure {
    let mut homes = Homes::default();
    for (path, id, name) in piles {
        let config = Content {
            path: join(path, &[PILE_DIR, CONFIG_FILE]),
            kind: FileKind::File,
            bytes: config::render(id, name).into_bytes(),
        };
        homes.configs.push(config.path.clone());
        homes.homes.push(Home {
            layout: &crate::home::TESTED,
            dir: join(path, &[PILE_DIR]),
            path: path.to_string(),
            claims: None,
            name: None,
            refused: None,
            excludes: Vec::new(),
            files: vec![config],
        });
    }
    structure(&homes).unwrap()
}

/// /, /lib, /lib/sub, /lib-v2.
fn repository() -> Structure {
    declared(&[
        ("/", A, "top"),
        ("/lib", B, "lib"),
        ("/lib/sub", C, ""),
        ("/lib-v2", D, "v2"),
    ])
}

fn paths(piles: &[&Pile]) -> Vec<String> {
    piles.iter().map(|p| p.path.clone()).collect()
}

#[test]
fn a_path_is_in_the_nearest_pile_above_it() {
    let s = repository();
    let owner = |p: &str| s.owner(p).map(|p| p.path.as_str());
    assert_eq!(owner("/lib/src/a.rs"), Some("/lib"));
    assert_eq!(owner("/lib/sub/x"), Some("/lib/sub"));
    assert_eq!(owner("/lib-v2/x"), Some("/lib-v2"));
    assert_eq!(owner("/library/x"), Some("/"));
    assert_eq!(owner("/lib"), Some("/lib"));
    assert_eq!(s.parent("/lib/sub").map(|p| p.path.as_str()), Some("/lib"));
    assert_eq!(s.parent("/"), None);
    assert_eq!(paths(&s.children("/")), ["/lib", "/lib-v2"]);
    assert_eq!(paths(&s.children("/lib")), ["/lib/sub"]);
    assert_eq!(paths(&s.from("/lib")), ["/lib", "/lib/sub"]);
    assert_eq!(s.own("/lib").except, ["/lib/sub"]);
}

#[test]
fn a_repository_whose_top_is_not_a_pile_has_paths_in_no_pile() {
    let s = declared(&[("/a", A, "")]);
    assert!(s.owner("/b/x").is_none());
    assert_eq!(s.parent("/a").map(|p| p.path.clone()), None);
}

#[test]
fn a_pile_is_mounted_in_its_parent_at_its_path_relative_to_it() {
    let s = repository();
    let mount = |p: &str| s.mount(p).map(|(m, at)| (m.path.clone(), at));
    assert_eq!(mount("/lib/sub"), Some(("/lib".into(), "sub".into())));
    assert_eq!(mount("/lib-v2"), Some(("/".into(), "lib-v2".into())));
    assert_eq!(mount("/"), None);
    assert_eq!(paths(&s.tops()), ["/"]);

    let s = declared(&[("/a", A, ""), ("/b/c", B, ""), ("/b/c/d/e", C, "")]);
    assert_eq!(paths(&s.tops()), ["/a", "/b/c"]);
    assert_eq!(
        s.mount("/b/c/d/e").map(|(m, at)| (m.path.clone(), at)),
        Some(("/b/c".into(), "d/e".into()))
    );
}

#[test]
fn ids_and_names_two_piles_claim_are_named_with_every_claimant() {
    let s = declared(&[("/", A, "one"), ("/copy", A, "one"), ("/other", B, "")]);
    assert_eq!(paths(&s.duplicate_ids()[A]), ["/", "/copy"]);
    assert_eq!(paths(&s.duplicate_names()["one"]), ["/", "/copy"]);
    assert_eq!(s.by_name("one").len(), 2);
    assert_eq!(s.names(), ["one"]);
}

#[test]
fn a_heading_names_the_pile_first_then_its_path_and_short_id() {
    let s = repository();
    assert_eq!(s.find("/lib").unwrap().heading(), "@lib  :/lib  bbbbbbbb");
    assert_eq!(s.find("/lib/sub").unwrap().heading(), ":/lib/sub  cccccccc");
    assert_eq!(s.find("/lib/sub").unwrap().handle(), ":/lib/sub");
    assert_eq!(s.find("/").unwrap().intent_path(), "/.pile/intent.md");
    assert_eq!(shown("/"), ":/");
    assert_eq!(shown("/lib/a"), ":/lib/a");
}

fn moved(from: &str, to: &str) -> Change {
    Change {
        from: Some(from.into()),
        ..Change::new(to, ChangeKind::Moved)
    }
}

#[test]
fn a_change_goes_to_its_pile_and_a_move_across_a_boundary_to_both() {
    let s = repository();
    let changes = [
        Change::new("/lib/sub/x", ChangeKind::Modified),
        Change::new("/README", ChangeKind::Untracked),
        moved("/lib/a", "/lib/b"),
        moved("/lib/c", "/lib-v2/c"),
    ];
    let v = arrange(&s, "/", &changes);
    type Seen<'a> = (&'a str, &'a str, &'a str, &'a str, bool);
    let by: Vec<(&str, Vec<Seen>)> = v
        .groups
        .iter()
        .map(|g| {
            let es = g
                .entries
                .iter()
                .map(|e| {
                    (
                        e.letter(),
                        e.path.as_str(),
                        e.from.as_str(),
                        e.to.as_str(),
                        e.crossed,
                    )
                })
                .collect();
            (g.pile.path.as_str(), es)
        })
        .collect();
    assert_eq!(
        by,
        [
            ("/", vec![("?", "/README", "", "", false)]),
            (
                "/lib",
                vec![
                    ("R", "/lib/b", "/lib/a", "", false),
                    ("D", "/lib/c", "", "/lib-v2/c", true),
                ]
            ),
            ("/lib-v2", vec![("A", "/lib-v2/c", "/lib/c", "", true)]),
            ("/lib/sub", vec![("M", "/lib/sub/x", "", "", false)]),
        ]
    );
}

#[test]
fn standing_in_a_pile_scopes_the_piles_and_what_is_in_no_pile() {
    let s = declared(&[("/a", A, ""), ("/a/b", B, "")]);
    let changes = [
        Change::new("/a/b/x", ChangeKind::Added),
        Change::new("/stray", ChangeKind::Untracked),
        moved("/a/y", "/out/y"),
    ];
    let wide = arrange(&s, "/", &changes);
    assert_eq!(wide.in_no_pile.len(), 2);
    let a = &wide.in_no_pile[0];
    assert_eq!(
        (a.letter(), a.path.as_str(), a.from.as_str(), a.crossed),
        ("A", "/out/y", "/a/y", true)
    );
    let narrow = arrange(&s, "/a/b", &changes);
    assert_eq!(narrow.groups.len(), 1);
    assert_eq!(narrow.groups[0].entries.len(), 1);
    assert!(narrow.in_no_pile.is_empty());
}

#[test]
fn a_change_to_a_piles_intent_is_its_intent_written() {
    let s = repository();
    let changes = [
        Change::new("/lib/.pile/intent.md", ChangeKind::Modified),
        Change::new("/lib/sub/.pile/notes.md", ChangeKind::Added),
        Change::new("/lib-v2/intent.md", ChangeKind::Added),
    ];
    let v = arrange(&s, "/", &changes);
    let written: Vec<(&str, bool)> = v
        .groups
        .iter()
        .map(|g| (g.pile.path.as_str(), g.intent_written()))
        .collect();
    assert_eq!(
        written,
        [
            ("/", false),
            ("/lib", true),
            ("/lib-v2", false),
            ("/lib/sub", false)
        ]
    );
}

#[test]
fn a_change_to_a_piles_toml_is_its_declarations_written() {
    let s = repository();
    let changes = [
        Change::new("/lib/.pile/links.toml", ChangeKind::Added),
        Change::new("/lib/sub/.pile/notes.md", ChangeKind::Added),
        Change::new("/lib-v2/links.toml", ChangeKind::Added),
    ];
    let v = arrange(&s, "/", &changes);
    let written: Vec<(&str, bool)> = v
        .groups
        .iter()
        .map(|g| (g.pile.path.as_str(), g.declarations_written()))
        .collect();
    assert_eq!(
        written,
        [
            ("/", false),
            ("/lib", true),
            ("/lib-v2", false),
            ("/lib/sub", false)
        ]
    );
}
