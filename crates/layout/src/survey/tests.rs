//! What the survey puts together, read with the layouts made up for the
//! tests: every layout's homes in the order of their paths, and what none
//! of them sees alone. What a real layout finds of its own homes is tested
//! in its crate, and the report doctor puts together is pinned in the
//! suite of crates/pile.

use piles::INTENT_FILE;
use storage::memory::Memory;
use storage::{State, Storage};

use super::*;
use crate::tests::{LAYOUTS, LEFT, RIGHT, codes};

const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const C: &str = "cccccccccccccccccccccccccccccccc";

/// What the layouts find of the working copy's homes.
fn surveyed(m: &Memory) -> Sites {
    let homes = crate::homes(&m.declarations(&State::Working).unwrap(), LAYOUTS);
    survey(m, &homes, LAYOUTS).unwrap()
}

fn site<'a>(s: &'a Sites, dir: &str) -> &'a Site {
    s.homes.iter().find(|h| h.home.dir == dir).unwrap()
}

/// Two piles of two layouts covering /x, and one whose config holds a key
/// only the other layout keeps, with a file nothing reads and a config
/// inside its home.
fn mixed() -> Memory {
    let mut m = Memory::new();
    m.write("/.pile/left/a/config", LEFT.config(A, "", "/x"));
    m.write("/.pile/right/b/config", RIGHT.config(B, "b", "/x"));
    m.write(
        "/.pile/left/c/config",
        format!("{}name = c\n", LEFT.config(C, "", "/c")),
    );
    m.write("/.pile/left/c/inner/config", "");
    m.write("/.pile/left/c/links.toml", "");
    m.write("/.pile/left/c/diagrams/flow.diagram", "");
    m.write("/.pile/left/c/notes.md", "");
    m.write("/.pile/left/c/intent.md", "Why.\n");
    m.write("/.pile/left/loose.md", "");
    m.write("/src/stray", "");
    m.write("/x/f.rs", "");
    m.write("/c/f.rs", "");
    m
}

#[test]
fn every_layout_s_homes_are_surveyed_in_the_order_of_their_paths() {
    let s = surveyed(&mixed());
    let at: Vec<(&str, &str)> = (s.homes.iter())
        .map(|h| (h.home.path.as_str(), h.home.dir.as_str()))
        .collect();
    assert_eq!(
        at,
        [
            ("/c", "/.pile/left/c"),
            ("/x", "/.pile/left/a"),
            ("/x", "/.pile/right/b"),
        ]
    );
    // What two layouts find alike is heard once, and what each says of the
    // files in none of its homes is kept.
    assert_eq!(codes(&s.loose), ["stray"]);
    assert_eq!(s.loose[0].file, "/src/stray");
    assert_eq!(codes(&s.unhomed), ["unread-file"]);
    assert_eq!(s.unhomed[0].file, "/.pile/left/loose.md");
}

#[test]
fn a_home_is_held_to_what_every_home_is_whichever_its_layout() {
    let s = surveyed(&mixed());
    let c = site(&s, "/.pile/left/c");
    // What is in the home first, in the order of its files, then a key of
    // another layout. Its intent, its .toml files and its diagrams are read.
    assert_eq!(
        codes(&c.findings),
        ["pile-in-pile-directory", "unread-file", "key-not-in-layout"]
    );
    let files: Vec<&str> = c.findings.iter().map(|f| f.file.as_str()).collect();
    assert_eq!(
        files,
        [
            "/.pile/left/c/inner/config",
            "/.pile/left/c/notes.md",
            "/.pile/left/c/config",
        ]
    );
    let inner = &c.findings[0];
    assert_eq!(inner.severity, Severity::Problem);
    assert!(inner.message.contains("a pile's home"), "{}", inner.message);
    assert!(inner.fix.contains("out of the home"), "{}", inner.fix);
    assert_eq!(c.findings[1].severity, Severity::Note);
    let key = &c.findings[2];
    assert_eq!(key.line, Some(7));
    assert_eq!(
        key.message,
        "name is a key of a right pile's config, and this pile is left, where its config has no \
         name"
    );
    assert_eq!(
        key.fix,
        "remove the name line. the guide says how a pile moves between layouts"
    );
    // A key no layout keeps but its own is no finding.
    assert!(
        site(&s, "/.pile/right/b")
            .findings
            .iter()
            .all(|f| f.code != "key-not-in-layout")
    );
}

#[test]
fn a_path_two_homes_of_two_layouts_declare_is_a_problem_of_each() {
    let s = surveyed(&mixed());
    let left = site(&s, "/.pile/left/a");
    let right = site(&s, "/.pile/right/b");
    assert_eq!(codes(&left.findings), ["path-claimed-twice"]);
    assert_eq!(codes(&right.findings), ["path-claimed-twice"]);
    let f = &left.findings[0];
    assert_eq!(f.file, "/.pile/left/a/config");
    assert!(
        f.message
            .starts_with(":/x is declared by :/.pile/right/b too, and a path is one pile's"),
        "{}",
        f.message
    );
    // Each names the other's removal, as the other's layout spells it.
    assert_eq!(
        f.fix,
        "keep one declaration. To keep this one, rm -r .pile/right/b. the guide says how a pile \
         moves between layouts"
    );
    assert!(right.findings[0].fix.contains("rm -r .pile/left/a."));
    // A home with no path of its own claims none.
    assert!(
        site(&s, "/.pile/left/c")
            .findings
            .iter()
            .all(|f| f.code != "path-claimed-twice")
    );
}

#[test]
fn a_repository_whose_homes_are_well_has_nothing_to_report() {
    let mut m = Memory::new();
    m.write("/.pile/left/a/config", LEFT.config(A, "", "/a"));
    m.write(&format!("/.pile/left/a/{INTENT_FILE}"), "Why.\n");
    m.write("/.pile/right/b/config", RIGHT.config(B, "b", "/b"));
    let s = surveyed(&m);
    assert_eq!(s.homes.len(), 2);
    assert!(s.homes.iter().all(|h| h.findings.is_empty() && h.committed));
    assert!(s.loose.is_empty() && s.unhomed.is_empty());
}
