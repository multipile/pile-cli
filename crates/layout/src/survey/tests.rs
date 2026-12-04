//! The layout's survey, read from repositories held in memory: what only
//! the layout can see, where a home is and what history says of it. The
//! checks of a pile on its own are tested in crates/piles, on homes made by
//! hand, and the report doctor puts together from both is pinned in the
//! suite of crates/pile.

use piles::config::render;
use piles::doctor::{Is, Survey, examine_pile, gather};
use piles::{INTENT_FILE, join};
use storage::memory::Memory;

use super::*;
use crate::git_commons::moved_folder;
use crate::tests::LAYOUTS;
use piles::{CONFIG_FILE, PILE_DIR};
use storage::{FileKind, State};

/// What the layout finds of the working copy's homes.
fn surveyed(m: &Memory) -> Result<Sites, storage::Error> {
    let homes = crate::homes(&m.declarations(&State::Working)?, LAYOUTS);
    survey(m, &homes, LAYOUTS)
}

const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

fn declare(m: &mut Memory, path: &str, id: &str, name: &str, intent: Option<&str>) {
    m.write(&join(path, &[PILE_DIR, CONFIG_FILE]), render(id, name));
    if let Some(text) = intent {
        m.write(&join(path, &[PILE_DIR, INTENT_FILE]), text);
    }
}

/// The site of the home that covers path.
fn site<'a>(s: &'a Sites, path: &str) -> &'a Site {
    s.homes.iter().find(|h| h.home.path == path).unwrap()
}

/// What its history says of the home at path, once the checks of a pile
/// on its own have said whether its config reads.
fn history(s: &Sites, path: &str) -> Option<Finding> {
    let site = site(s, path);
    site.history(examine_pile(&site.home, &crate::keys(LAYOUTS)).is == Is::Pile)
}

/// What the layout finds of the home at path: where it is, the files it
/// holds and what a home with no config is, then its history.
fn codes(s: &Sites, path: &str) -> Vec<&'static str> {
    let mut codes: Vec<&'static str> = site(s, path).findings.iter().map(|f| f.code).collect();
    codes.extend(history(s, path).map(|f| f.code));
    codes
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
    assert_eq!(s.homes.len(), 2);
    assert!(s.loose.is_empty());
    for path in ["/", "/lib"] {
        assert!(codes(&s, path).is_empty(), "{s:?}");
        assert!(site(&s, path).committed);
        assert!(!site(&s, path).unmade);
    }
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
    assert_eq!(site(&s, "/lib").findings[0].file, "/lib/.pile/guide/one.md");
    assert_eq!(codes(&s, "/stray"), ["unread-file", "not-a-pile"]);
    assert!(!site(&s, "/stray").unmade);
    assert_eq!(codes(&s, "/new"), ["not-committed"]);
    assert!(!site(&s, "/new").committed);
    let every = s.homes.iter().flat_map(|h| &h.findings);
    assert!(every.into_iter().all(|f| f.severity == Severity::Note));
}

#[test]
fn a_pile_whose_config_is_gone_from_the_working_copy_is_being_unmade() {
    let mut m = well();
    m.remove("/lib/.pile/config");
    let s = surveyed(&m).unwrap();
    assert!(site(&s, "/lib").unmade);
    assert_eq!(codes(&s, "/lib"), ["unmade"]);
    m.remove("/lib/.pile/intent.md");
    let s = surveyed(&m).unwrap();
    assert!(site(&s, "/lib").home.files.is_empty());
    assert!(site(&s, "/lib").unmade);
    assert_eq!(codes(&s, "/lib"), ["unmade"]);
}

#[test]
fn a_config_whose_pile_does_not_read_is_left_to_the_pile_s_checks() {
    let mut m = Memory::new();
    m.write("/.pile/config", "not a config");
    let s = surveyed(&m).unwrap();
    // A config refused is a config: no finding of history is made of it,
    // and it is not being unmade.
    assert_eq!(codes(&s, "/"), Vec::<&str>::new());
    assert!(!site(&s, "/").unmade);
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
    assert!(s.homes.iter().all(|h| h.home.path != "/lib/.pile/inner"));
    let inside = site(&s, "/lib")
        .findings
        .iter()
        .find(|f| f.code == "pile-in-pile-directory")
        .unwrap();
    assert_eq!(inside.severity, Severity::Problem);
    let piles = crate::locate(&m.declarations(&State::Working).unwrap(), LAYOUTS)
        .unwrap()
        .structure;
    assert!(piles.find("/lib/.pile/inner").is_none());
}

#[test]
fn another_repository_inside_one_is_a_note_and_a_pile_file_a_problem() {
    let mut m = well();
    m.write_kind("/lib/vendor/other", FileKind::Submodule, "");
    m.write("/lib/docs/.pile", "not a directory");
    m.write("/loose/.pile", "");
    let s = surveyed(&m).unwrap();
    // In no home: which pile each is in is for the piles to say.
    assert!(site(&s, "/lib").findings.is_empty());
    let loose: Vec<(&str, &str)> = s.loose.iter().map(|f| (f.code, f.file.as_str())).collect();
    assert_eq!(
        loose,
        [
            ("pile-directory-is-a-file", "/lib/docs/.pile"),
            ("holds-repository", "/lib/vendor/other"),
            ("pile-directory-is-a-file", "/loose/.pile"),
        ]
    );
    let problem = |f: &Finding| f.severity == Severity::Problem;
    assert_eq!(s.loose.iter().filter(|f| problem(f)).count(), 2);
}

#[test]
fn a_finding_added_joins_the_row_whose_home_holds_its_file() {
    let mut m = well();
    m.write("/lib/.pile/inner/.pile/notes.md", "");
    // The rows of the homes, as doctor gathers them.
    let rows = surveyed(&m)
        .unwrap()
        .homes
        .iter()
        .map(|h| examine_pile(&h.home, &crate::keys(LAYOUTS)))
        .collect();
    let mut s: Survey = gather(rows);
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

/// What the layout finds of the home at dir, in the order found.
fn codes_at(s: &Sites, dir: &str) -> Vec<&'static str> {
    let site = s.homes.iter().find(|h| h.home.dir == dir).unwrap();
    site.findings.iter().map(|f| f.code).collect()
}

fn central(m: &mut Memory, name: &str, body: &str) {
    m.write(&format!("/.pile/piles/{name}/config"), body);
    m.write(&format!("/.pile/piles/{name}/{INTENT_FILE}"), "Why.\n");
}

#[test]
fn a_central_home_is_held_to_its_layout() {
    let mut m = well();
    let head = format!("kind = gitpile\nversion = 1\nid = {A}\n");
    central(
        &mut m,
        "billing",
        &format!("{head}in-repo-path = billing\n"),
    );
    m.write("/billing/a.rs", "");
    central(&mut m, "gone", &format!("{head}in-repo-path = gone\n"));
    central(&mut m, "bad", &format!("{head}in-repo-path = ../x\n"));
    central(&mut m, "none", &head);
    central(
        &mut m,
        "Upper",
        &format!("{head}in-repo-path = billing/up\n"),
    );
    m.write("/billing/up/b.rs", "");
    central(
        &mut m,
        "named",
        &format!("{head}name = named\nin-repo-path = billing/n\n"),
    );
    m.write("/billing/n/c.rs", "");
    central(&mut m, "twice", &format!("{head}in-repo-path = lib\n"));
    m.write(
        "/lib/.pile/config",
        format!("kind = gitpile\nversion = 1\nid = {B}\nname = lib\nin-repo-path = lib\n"),
    );
    m.write("/.pile/piles/loose.md", "");
    m.commit("central");
    let s = surveyed(&m).unwrap();

    assert!(codes_at(&s, "/.pile/piles/billing").is_empty());
    assert_eq!(codes_at(&s, "/.pile/piles/gone"), ["path-gone"]);
    assert_eq!(codes_at(&s, "/.pile/piles/bad"), ["path-invalid"]);
    assert_eq!(codes_at(&s, "/.pile/piles/none"), ["path-invalid"]);
    assert_eq!(codes_at(&s, "/.pile/piles/Upper"), ["invalid-name"]);
    assert_eq!(codes_at(&s, "/.pile/piles/named"), ["key-not-in-layout"]);
    assert_eq!(codes_at(&s, "/.pile/piles/twice"), ["path-claimed-twice"]);
    assert_eq!(
        codes_at(&s, "/lib/.pile"),
        ["key-not-in-layout", "path-claimed-twice"]
    );
    let gone = &s
        .homes
        .iter()
        .find(|h| h.home.dir == "/.pile/piles/gone")
        .unwrap()
        .findings[0];
    assert_eq!(
        (gone.file.as_str(), gone.line),
        ("/.pile/piles/gone/config", Some(4))
    );
    assert!(
        gone.fix.contains("pile set in-repo-path <path> @gone"),
        "{}",
        gone.fix
    );
    // A file directly in .pile/piles/ is in no home.
    assert!(s.homes.iter().all(|h| {
        h.home
            .files
            .iter()
            .all(|f| f.path != "/.pile/piles/loose.md")
    }));
}

#[test]
fn a_central_home_with_no_config_is_not_a_pile_and_says_how_to_declare_it() {
    let mut m = well();
    m.write("/.pile/piles/billing/intent.md", "Why.\n");
    let s = surveyed(&m).unwrap();
    let site = s
        .homes
        .iter()
        .find(|h| h.home.dir == "/.pile/piles/billing")
        .unwrap();
    assert_eq!(site.findings[0].code, "not-a-pile");
    assert!(
        site.findings[0]
            .fix
            .contains("pile init --central --set name=billing")
    );
}

#[test]
fn a_folder_s_files_moved_together_say_where_the_folder_went() {
    // Each file as far below the new folder as it was below the old.
    assert_eq!(
        moved_folder(
            "/services/billing",
            &[
                ("/services/billing/pay.rs", "/apps/pay/pay.rs"),
                ("/services/billing/src/a.rs", "/apps/pay/src/a.rs"),
                ("/web/index.html", "/site/index.html"),
            ]
        )
        .as_deref(),
        Some("/apps/pay")
    );
    // A file renamed as it moved says no place, and is under the one the
    // others say.
    assert_eq!(
        moved_folder(
            "/a",
            &[("/a/x/f.rs", "/b/x/f.rs"), ("/a/README", "/b/README.md")]
        )
        .as_deref(),
        Some("/b")
    );
    // Not merely what the new paths have in common: one file moved deeper
    // still says the folder, and not the folder below it.
    assert_eq!(
        moved_folder("/a", &[("/a/x/f.rs", "/b/c/x/f.rs")]).as_deref(),
        Some("/b/c")
    );
    // A path that only begins as old does is not under it.
    assert_eq!(moved_folder("/a", &[("/ab/f", "/c/f")]), None);
}

#[test]
fn a_folder_split_moved_to_the_top_or_not_moved_says_no_place() {
    // Split in two.
    assert_eq!(
        moved_folder("/a", &[("/a/f", "/b/f"), ("/a/g", "/c/g")]),
        None
    );
    // One file says a place, and another moved outside it.
    assert_eq!(
        moved_folder("/a", &[("/a/f", "/b/f"), ("/a/g", "/c/h")]),
        None
    );
    // To the top, which a central pile cannot cover.
    assert_eq!(moved_folder("/a", &[("/a/f", "/f")]), None);
    // Renamed as they moved, every one: nothing says where the folder is.
    assert_eq!(moved_folder("/a", &[("/a/f", "/b/g")]), None);
    assert_eq!(moved_folder("/a", &[]), None);
}

const C: &str = "cccccccccccccccccccccccccccccccc";
const D: &str = "dddddddddddddddddddddddddddddddd";

/// A repository with `@billing` declared centrally over `/billing`, its
/// two files committed.
fn billing() -> Memory {
    let mut m = well();
    central(
        &mut m,
        "billing",
        &format!("kind = gitpile\nversion = 1\nid = {C}\nin-repo-path = billing\n"),
    );
    m.write("/billing/pay.rs", "fn pay() {}\n");
    m.write("/billing/src/bill.rs", "fn bill() {}\n");
    m.commit("billing");
    m
}

fn finding_at<'a>(s: &'a Sites, dir: &str) -> &'a Finding {
    &s.homes.iter().find(|h| h.home.dir == dir).unwrap().findings[0]
}

#[test]
fn a_central_folder_moved_by_git_is_path_moved_committed_or_not() {
    let mut m = billing();
    m.rename("/billing/pay.rs", "/services/pay/pay.rs");
    m.rename("/billing/src/bill.rs", "/services/pay/src/bill.rs");
    for committed in [false, true] {
        if committed {
            m.commit("move billing");
        }
        let s = surveyed(&m).unwrap();
        let f = finding_at(&s, "/.pile/piles/billing");
        assert_eq!(f.code, "path-moved", "{committed}: {f:?}");
        assert_eq!(f.line, Some(4));
        assert!(
            f.message.contains("move to :/services/pay"),
            "{}",
            f.message
        );
        assert!(
            f.fix
                .starts_with("point it at the folder where it is now: pile set in-repo-path services/pay @billing. Or move the pile into the tree, into services/pay/.pile."),
            "{}",
            f.fix
        );
    }
}

#[test]
fn a_central_folder_removed_split_or_never_committed_is_path_gone() {
    // Removed outright.
    let mut m = billing();
    m.remove("/billing/pay.rs");
    m.remove("/billing/src/bill.rs");
    assert_eq!(
        codes_at(&surveyed(&m).unwrap(), "/.pile/piles/billing"),
        ["path-gone"]
    );

    // Split in two.
    let mut m = billing();
    m.rename("/billing/pay.rs", "/pay/pay.rs");
    m.rename("/billing/src/bill.rs", "/bill/src/bill.rs");
    assert_eq!(
        codes_at(&surveyed(&m).unwrap(), "/.pile/piles/billing"),
        ["path-gone"]
    );

    // Moved to the top, which no central pile covers.
    let mut m = billing();
    m.rename("/billing/pay.rs", "/pay.rs");
    m.rename("/billing/src/bill.rs", "/src/bill.rs");
    assert_eq!(
        codes_at(&surveyed(&m).unwrap(), "/.pile/piles/billing"),
        ["path-gone"]
    );

    // Never committed, so there is no history to look in.
    let mut m = well();
    central(
        &mut m,
        "billing",
        &format!("kind = gitpile\nversion = 1\nid = {C}\nin-repo-path = billing\n"),
    );
    m.write_untracked("/elsewhere/pay.rs", "fn pay() {}\n");
    assert_eq!(
        codes_at(&surveyed(&m).unwrap(), "/.pile/piles/billing"),
        ["path-gone"]
    );

    // Moved, and part of it kept at the old path: the path is not gone.
    let mut m = billing();
    m.rename("/billing/src/bill.rs", "/bill/src/bill.rs");
    assert!(codes_at(&surveyed(&m).unwrap(), "/.pile/piles/billing").is_empty());
}

/// Where the finding of `@billing` says its folder is now, and None when it
/// is path-gone.
fn billing_moved_to(m: &Memory) -> Option<String> {
    let s = surveyed(m).unwrap();
    let f = finding_at(&s, "/.pile/piles/billing");
    match f.code {
        "path-moved" => {
            let fix = f
                .fix
                .strip_prefix("point it at the folder where it is now: pile set in-repo-path ")?;
            let (path, rest) = fix.split_once(' ')?;
            assert!(rest.starts_with("@billing."), "{}", f.fix);
            Some(path.to_string())
        }
        "path-gone" => None,
        code => panic!("{code}: {f:?}"),
    }
}

#[test]
fn a_central_folder_moved_onto_another_pile_s_path_or_into_a_folder_is_path_gone() {
    // Into the folder another pile covers, which that pile emptied: a set
    // that named it would refuse, as two piles would cover one path.
    let mut m = billing();
    central(
        &mut m,
        "other",
        &format!("kind = gitpile\nversion = 1\nid = {D}\nin-repo-path = other\n"),
    );
    m.write("/other/o.rs", "fn o() {}\n");
    m.commit("other");
    m.remove("/other/o.rs");
    m.commit("empty other");
    m.rename("/billing/pay.rs", "/other/pay.rs");
    m.rename("/billing/src/bill.rs", "/other/src/bill.rs");
    assert_eq!(billing_moved_to(&m), None);
    // Committed, the same.
    m.commit("move billing into other");
    assert_eq!(billing_moved_to(&m), None);

    // Into a folder in the tree whose pile covers it: the same.
    let mut m = billing();
    m.rename("/billing/pay.rs", "/lib/pay.rs");
    m.rename("/billing/src/bill.rs", "/lib/src/bill.rs");
    assert_eq!(billing_moved_to(&m), None);

    // Into a folder that had files of its own: the files moved into it,
    // and the folder did not move.
    let mut m = billing();
    m.write("/web/index.html", "<p>\n");
    m.commit("web");
    m.rename("/billing/pay.rs", "/web/pay.rs");
    m.rename("/billing/src/bill.rs", "/web/src/bill.rs");
    assert_eq!(billing_moved_to(&m), None);
    m.commit("move billing into web");
    assert_eq!(billing_moved_to(&m), None);
}

#[test]
fn a_committed_move_is_found_through_every_edit_after_it() {
    let mut m = billing();
    m.rename("/billing/pay.rs", "/b/pay.rs");
    m.rename("/billing/src/bill.rs", "/b/src/bill.rs");
    m.commit("move billing");
    // Every file rewritten after the move: from the revision before it to
    // the working copy, nothing is a move.
    m.write("/b/pay.rs", "fn pay_everything() {}\n");
    m.write("/b/src/bill.rs", "fn bill_everyone() {}\n");
    m.commit("rewrite billing");
    assert_eq!(billing_moved_to(&m).as_deref(), Some("b"));
}

#[test]
fn a_folder_moved_twice_is_followed_to_where_it_is_now() {
    // Moved in a commit, then again in the working copy.
    let mut m = billing();
    m.rename("/billing/pay.rs", "/b/pay.rs");
    m.rename("/billing/src/bill.rs", "/b/src/bill.rs");
    m.commit("to b");
    m.write("/b/pay.rs", "fn pay_more() {}\n");
    m.commit("edit b");
    m.rename("/b/pay.rs", "/c/pay.rs");
    m.rename("/b/src/bill.rs", "/c/src/bill.rs");
    assert_eq!(billing_moved_to(&m).as_deref(), Some("c"));
    // And committed.
    m.commit("to c");
    assert_eq!(billing_moved_to(&m).as_deref(), Some("c"));

    // Moved, then removed: nowhere to point at.
    let mut m = billing();
    m.rename("/billing/pay.rs", "/b/pay.rs");
    m.rename("/billing/src/bill.rs", "/b/src/bill.rs");
    m.commit("to b");
    m.remove("/b/pay.rs");
    m.remove("/b/src/bill.rs");
    assert_eq!(billing_moved_to(&m), None);
    m.commit("remove b");
    assert_eq!(billing_moved_to(&m), None);
}
