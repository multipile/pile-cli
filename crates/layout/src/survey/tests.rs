//! The survey, read from repositories held in memory: what only the layout
//! can see, where a home is and what history says of it. The checks of a
//! pile on its own are tested in crates/piles, on homes made by hand.

use piles::config::render;
use piles::{INTENT_FILE, join};
use storage::memory::Memory;

use super::*;

/// The survey of the working copy's declarations.
fn surveyed(m: &Memory) -> Result<Survey, storage::Error> {
    survey(m, &m.declarations(&State::Working)?)
}

const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

fn declare(m: &mut Memory, path: &str, id: &str, name: &str, intent: Option<&str>) {
    m.write(&join(path, &[PILE_DIR, CONFIG_FILE]), render(id, name));
    if let Some(text) = intent {
        m.write(&join(path, &[PILE_DIR, INTENT_FILE]), text);
    }
}

fn codes(s: &Survey, path: &str) -> Vec<&'static str> {
    s.find(path)
        .unwrap()
        .findings
        .iter()
        .map(|f| f.code)
        .collect()
}

/// A repository whose piles are all well, committed.
fn well() -> Memory {
    let mut m = Memory::new();
    declare(&mut m, "/", A, "top", Some("The whole of it.\n"));
    declare(&mut m, "/lib", B, "lib", Some("The parser.\n"));
    m.commit("declare");
    m
}

#[test]
fn a_repository_whose_piles_are_well_has_nothing_to_report() {
    let s = surveyed(&well()).unwrap();
    assert_eq!(s.rows.len(), 2);
    assert!(s.rows.iter().all(|r| r.findings.is_empty()), "{s:?}");
    assert!(!s.failed());
    let lib = s.find("/lib").unwrap();
    assert_eq!((lib.is, lib.headline.as_str()), (Is::Pile, "The parser."));
    assert_eq!(lib.parent.as_deref(), Some("/"));
    assert!(lib.committed);
}

#[test]
fn unread_files_an_uncommitted_pile_and_a_pile_directory_with_no_config_are_notes() {
    let mut m = well();
    // A .toml file is crates/graph's to read, and to report on.
    m.write("/lib/.pile/links.toml", "");
    m.write("/lib/.pile/notes.md", "");
    m.write("/lib/.pile/guide/one.md", "");
    m.write("/stray/.pile/notes.txt", "");
    declare(
        &mut m,
        "/new",
        "5".repeat(32).as_str(),
        "new",
        Some("New.\n"),
    );
    let s = surveyed(&m).unwrap();
    assert_eq!(codes(&s, "/lib"), ["unread-file", "unread-file"]);
    assert_eq!(
        s.find("/lib").unwrap().findings[0].file,
        "/lib/.pile/guide/one.md"
    );
    assert_eq!(codes(&s, "/stray"), ["unread-file", "not-a-pile"]);
    assert_eq!(s.find("/stray").unwrap().is, Is::NotAPile);
    assert_eq!(codes(&s, "/new"), ["not-committed"]);
    assert!(!s.failed());
    assert_eq!((s.piles(), s.declaring_none()), (3, 1));
}

#[test]
fn a_pile_whose_config_is_gone_from_the_working_copy_is_being_unmade() {
    let mut m = well();
    m.remove("/lib/.pile/config");
    let s = surveyed(&m).unwrap();
    let lib = s.find("/lib").unwrap();
    assert_eq!((lib.is, codes(&s, "/lib")), (Is::Unmade, vec!["unmade"]));
    m.remove("/lib/.pile/intent.md");
    assert_eq!(surveyed(&m).unwrap().find("/lib").unwrap().is, Is::Unmade);
}

#[test]
fn a_config_inside_a_pile_directory_declares_nothing_and_is_a_problem() {
    let mut m = well();
    declare(
        &mut m,
        "/lib/.pile/inner",
        "6".repeat(32).as_str(),
        "inner",
        Some("Inner.\n"),
    );
    let s = surveyed(&m).unwrap();
    assert!(s.find("/lib/.pile/inner").is_none());
    let lib = codes(&s, "/lib");
    assert!(lib.contains(&"pile-in-pile-directory"), "{lib:?}");
    assert!(s.failed());
    let piles = crate::discover(&m, &State::Working).unwrap().structure;
    assert!(piles.find("/lib/.pile/inner").is_none());
}

#[test]
fn another_repository_inside_one_is_a_note_and_a_pile_file_a_problem() {
    let mut m = well();
    m.write_kind("/lib/vendor/other", FileKind::Submodule, "");
    m.write("/lib/docs/.pile", "not a directory");
    m.write("/loose/.pile", "");
    let s = surveyed(&m).unwrap();
    let lib = codes(&s, "/lib");
    assert_eq!(lib, ["pile-directory-is-a-file", "holds-repository"]);
    // With no pile above it, the finding is kept on its own.
    let mut bare = Memory::new();
    bare.write("/x/.pile", "");
    let s = surveyed(&bare).unwrap();
    assert_eq!(s.in_no_pile[0].code, "pile-directory-is-a-file");
    assert!(s.failed());
}

#[test]
fn a_finding_added_joins_the_row_whose_home_holds_its_file() {
    let mut m = well();
    m.write("/lib/.pile/inner/.pile/notes.md", "");
    let mut s = surveyed(&m).unwrap();
    let before = |path: &str| s.find(path).unwrap().findings.len();
    let (top, lib) = (before("/"), before("/lib"));
    let f = |file: &str| Finding {
        code: "x",
        severity: Severity::Note,
        file: file.to_string(),
        line: None,
        column: None,
        message: String::new(),
        fix: String::new(),
    };
    s.add(vec![
        f("/.pile/a.toml"),
        f("/lib/.pile/b.toml"),
        f("/lib/.pile/inner/.pile/c.toml"),
        f("/lib/.pile-old/d.toml"),
    ]);
    let added = |path: &str, already: usize| -> Vec<String> {
        s.by_home(&s.find(path).unwrap().home).unwrap().findings[already..]
            .iter()
            .map(|f| f.file.clone())
            .collect()
    };
    assert_eq!(added("/", top), ["/.pile/a.toml"]);
    // A .pile/ inside a home is part of it.
    assert_eq!(
        added("/lib", lib),
        ["/lib/.pile/b.toml", "/lib/.pile/inner/.pile/c.toml"]
    );
    // A folder named like a home is in none.
    let loose: Vec<&str> = s.in_no_pile.iter().map(|f| f.file.as_str()).collect();
    assert_eq!(loose, ["/lib/.pile-old/d.toml"]);
    assert!(s.by_home("/lib/.pile-old").is_none());
}
