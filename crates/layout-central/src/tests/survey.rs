//! What the survey finds of a central home: what is wrong with how it says
//! which pile it declares, what history says of it, and where git saw its
//! folder move.

use layout::{Sites, survey};
use piles::INTENT_FILE;
use piles::doctor::Finding;
use storage::memory::Memory;
use storage::{State, Storage};

use super::super::*;

/// The central layout alone, as a repository that keeps every pile
/// centrally is read.
const LAYOUTS: &[&dyn Layout] = &[&Central];

const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const C: &str = "cccccccccccccccccccccccccccccccc";
const D: &str = "dddddddddddddddddddddddddddddddd";

/// What the layout finds of the working copy's homes.
fn surveyed(m: &Memory) -> Result<Sites, storage::Error> {
    let homes = layout::homes(&m.declarations(&State::Working)?, LAYOUTS);
    survey(m, &homes, LAYOUTS)
}

/// A repository with a file or two, committed, and no pile.
fn well() -> Memory {
    let mut m = Memory::new();
    m.write("/README.md", "The whole of it.\n");
    m.write("/lib/parse.rs", "fn parse() {}\n");
    m.commit("start");
    m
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
    m.write("/.pile/piles/loose.md", "");
    m.commit("central");
    let s = surveyed(&m).unwrap();

    assert!(codes_at(&s, "/.pile/piles/billing").is_empty());
    assert_eq!(codes_at(&s, "/.pile/piles/gone"), ["path-gone"]);
    assert_eq!(codes_at(&s, "/.pile/piles/bad"), ["path-invalid"]);
    assert_eq!(codes_at(&s, "/.pile/piles/none"), ["path-invalid"]);
    assert_eq!(codes_at(&s, "/.pile/piles/Upper"), ["invalid-name"]);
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
    // A file directly in .pile/piles/ is in no home, and read by nothing.
    assert!(s.homes.iter().all(|h| {
        h.home
            .files
            .iter()
            .all(|f| f.path != "/.pile/piles/loose.md")
    }));
    let unhomed: Vec<(&str, &str)> = (s.unhomed.iter())
        .map(|f| (f.code, f.file.as_str()))
        .collect();
    assert_eq!(unhomed, [("unread-file", "/.pile/piles/loose.md")]);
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
fn a_central_folder_moved_onto_another_central_pile_s_path_or_into_a_folder_is_path_gone() {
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
