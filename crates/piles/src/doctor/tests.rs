//! The checks of a pile on its own, of homes made by hand, and the rows
//! gathered into a survey. The survey of a repository, which finds its
//! homes and adds what only their layout can see, is tested in
//! crates/layout and in the crate of each layout.

use storage::FileKind;

use super::*;
use crate::config::render;
use crate::{intent, join};

const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

/// The in-tree home of path, holding these files, each named in the home.
fn home(path: &str, files: &[(&str, FileKind, String)]) -> Home {
    let dir = join(path, &[crate::PILE_DIR]);
    Home {
        layout: &crate::home::TESTED,
        files: files
            .iter()
            .map(|(name, kind, text)| Content {
                path: join(&dir, &[name]),
                kind: *kind,
                bytes: text.clone().into_bytes(),
            })
            .collect(),
        dir,
        path: path.to_string(),
        claims: None,
        name: None,
        refused: None,
        excludes: Vec::new(),
    }
}

/// A home on its own, read with no key but the four every config reads.
fn examine(home: &Home) -> Row {
    examine_pile(home, &config::Keys::default())
}

fn file(name: &str, text: impl Into<String>) -> (&str, FileKind, String) {
    (name, FileKind::File, text.into())
}

fn codes(row: &Row) -> Vec<&'static str> {
    row.findings.iter().map(|f| f.code).collect()
}

/// The row of a pile at path, with this id and name, and this intent.
fn pile(path: &str, id: &str, name: &str, intent: &str) -> Row {
    examine(&home(
        path,
        &[
            file(CONFIG_FILE, render(id, name)),
            file(INTENT_FILE, intent),
        ],
    ))
}

/// The rows gathered, with each row's problems first, as a survey's are.
fn gathered(rows: Vec<Row>) -> Survey {
    let mut s = gather(rows);
    for row in &mut s.rows {
        row.findings.sort_by_key(|f| f.severity);
    }
    s
}

#[test]
fn a_pile_on_its_own_is_read_from_its_config_and_its_intent() {
    let row = examine(&home(
        "/lib",
        &[
            file(CONFIG_FILE, render(A, "")),
            file(INTENT_FILE, "# /lib\n\nThe parser.\n"),
        ],
    ));
    assert_eq!((row.is, row.headline.as_str()), (Is::Pile, "The parser."));
    assert_eq!(codes(&row), ["no-name", "intent-heading"]);
    // Whether a clone would have it is its layout's to say.
    assert!(!row.committed);
}

#[test]
fn a_home_with_no_config_is_no_pile_and_has_nothing_of_its_own_to_report() {
    let row = examine(&home("/x", &[file(INTENT_FILE, "Why.\n")]));
    assert_eq!((row.is, row.intent.as_deref()), (Is::NotAPile, None));
    assert!(row.findings.is_empty());
}

#[test]
fn a_config_that_cannot_be_read_or_is_a_link_is_refused() {
    let bad = examine(&home("/bad", &[file(CONFIG_FILE, "kind = gitpile\n")]));
    assert_eq!(
        (bad.is, codes(&bad)),
        (Is::Refused, vec!["unreadable-config"])
    );
    let link = examine(&home(
        "/link",
        &[(CONFIG_FILE, FileKind::Symlink, "../config".into())],
    ));
    assert_eq!(codes(&link), ["config-not-a-file"]);
}

#[test]
fn gathered_rows_know_their_parent_and_what_two_of_them_claim() {
    let pile = |path: &str, id: &str, name: &str| {
        examine(&home(
            path,
            &[
                file(CONFIG_FILE, render(id, name)),
                file(INTENT_FILE, "Why.\n"),
            ],
        ))
    };
    let s = gather(vec![
        pile("/", A, "top"),
        pile("/lib", B, "lib"),
        pile("/copy", B, "lib"),
    ]);
    assert_eq!(s.find("/lib").unwrap().parent.as_deref(), Some("/"));
    assert_eq!(
        codes(s.find("/copy").unwrap()),
        ["id-claimed-twice", "name-claimed-twice"]
    );
    assert!(s.find("/").unwrap().findings.is_empty());
    assert!(s.failed());
}

#[test]
fn a_config_that_cannot_be_read_names_its_line_and_is_still_a_pile_above_others() {
    let bad = examine(&home(
        "/bad",
        &[file(
            CONFIG_FILE,
            format!("kind = gitpile\nversion = 1\nid = {A}\ncolour = x\n"),
        )],
    ));
    let f = &bad.findings[0];
    assert_eq!(
        (f.code, f.severity, f.line, f.column),
        ("unreadable-config", Severity::Problem, Some(4), None)
    );
    assert_eq!(f.file, "/bad/.pile/config");
    assert!(
        f.message
            .contains("a config holds only kind, version, id and name"),
        "{}",
        f.message
    );
    let s = gathered(vec![
        pile("/", A, "top", "The whole of it.\n"),
        bad,
        pile("/bad/inner", &"7".repeat(32), "inner", "Inner.\n"),
    ]);
    // A refused config claims no id, so the top's id is still its own.
    assert!(s.find("/").unwrap().findings.is_empty());
    // And it is still the pile above the piles under it.
    assert_eq!(
        s.find("/bad/inner").unwrap().parent.as_deref(),
        Some("/bad")
    );
    assert!(s.failed());
}

#[test]
fn an_id_or_a_name_claimed_twice_is_a_problem_in_each_pile() {
    let s = gathered(vec![
        pile("/", A, "top", "The whole of it.\n"),
        pile("/copy", B, "lib", "A copy.\n"),
        pile("/lib", B, "lib", "The parser.\n"),
    ]);
    for path in ["/copy", "/lib"] {
        assert_eq!(
            codes(s.find(path).unwrap()),
            ["id-claimed-twice", "name-claimed-twice"]
        );
    }
    let lib = &s.find("/lib").unwrap().findings[0];
    assert!(lib.message.contains(":/copy"), "{}", lib.message);
    assert_eq!(lib.file, "/lib/.pile/config");
}

#[test]
fn an_intent_missing_empty_unanswered_unclosed_or_a_link_is_a_problem() {
    let none = examine(&home("/none", &[file(CONFIG_FILE, render(A, "none"))]));
    assert_eq!(codes(&none), ["no-intent"]);
    assert_eq!(codes(&pile("/empty", A, "empty", "  \n")), ["intent-empty"]);
    assert_eq!(
        codes(&pile("/asked", A, "asked", intent::template())),
        ["intent-unanswered"]
    );
    let open = pile("/open", A, "open", "A claim.\n<!-- never\nclosed\n");
    assert_eq!(codes(&open), ["intent-comment-unclosed"]);
    assert_eq!(
        (open.findings[0].line, open.findings[0].column),
        (Some(2), Some(1))
    );
    let link = examine(&home(
        "/link",
        &[
            file(CONFIG_FILE, render(A, "link")),
            (INTENT_FILE, FileKind::Symlink, "../../x".into()),
        ],
    ));
    assert_eq!(codes(&link), ["intent-not-a-file"]);
    assert_eq!(link.intent, None);
    let s = gathered(vec![none]);
    assert!(s.failed());
}

#[test]
fn a_heading_or_no_name_is_a_warning_and_does_not_fail() {
    let s = gathered(vec![pile("/", A, "", "# /\n\nThe whole of it.\n")]);
    let top = s.find("/").unwrap();
    assert_eq!(codes(top), ["no-name", "intent-heading"]);
    let heading = &top.findings[1];
    assert_eq!(
        (heading.severity, heading.line, heading.column),
        (Severity::Warning, Some(1), Some(1))
    );
    assert_eq!(top.headline, "The whole of it.");
    assert!(!s.failed());
}

#[test]
fn findings_added_from_elsewhere_join_the_row_of_their_pile_problems_first() {
    let mut s = gathered(vec![
        pile("/", A, "top", "The whole of it.\n"),
        pile("/lib", B, "lib", "The parser.\n"),
    ]);
    let f = |file: &str, severity| Finding {
        code: "x",
        severity,
        file: file.to_string(),
        line: None,
        column: None,
        message: String::new(),
        fix: String::new(),
    };
    s.add(vec![
        f("/lib/.pile/a.toml", Severity::Note),
        f("/lib/.pile/b.toml", Severity::Problem),
        f("/.pile/c.toml", Severity::Problem),
    ]);
    let lib = s.find("/lib").unwrap();
    let files: Vec<&str> = lib.findings.iter().map(|f| f.file.as_str()).collect();
    assert_eq!(files, ["/lib/.pile/b.toml", "/lib/.pile/a.toml"]);
    assert_eq!(s.find("/").unwrap().findings.len(), 1);
    assert!(s.failed());
}

#[test]
fn a_finding_within_a_subtree_joins_the_nearest_pile_whose_config_reads() {
    let mut s = gathered(vec![
        pile("/lib", B, "lib", "The parser.\n"),
        examine(&home("/lib/x", &[file(INTENT_FILE, "Why.\n")])),
    ]);
    let f = |file: &str, severity| Finding {
        code: "x",
        severity,
        file: file.to_string(),
        line: None,
        column: None,
        message: String::new(),
        fix: String::new(),
    };
    s.add_in_subtree(vec![
        f("/lib/x/vendor", Severity::Note),
        f("/lib/docs/.pile", Severity::Problem),
        f("/other/.pile", Severity::Problem),
    ]);
    let files = |path: &str| -> Vec<String> {
        s.find(path)
            .unwrap()
            .findings
            .iter()
            .map(|f| f.file.clone())
            .collect()
    };
    // A home with no config is no pile to hold it, and problems come first.
    assert_eq!(files("/lib"), ["/lib/docs/.pile", "/lib/x/vendor"]);
    assert!(files("/lib/x").is_empty());
    let loose: Vec<&str> = s.in_no_pile.iter().map(|f| f.file.as_str()).collect();
    assert_eq!(loose, ["/other/.pile"]);
}
