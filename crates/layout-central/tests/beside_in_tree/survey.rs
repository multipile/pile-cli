//! What the survey finds where a central home meets an in-tree one: a key
//! of one layout in a config of the other, a path both declare, and a
//! central folder moved onto a path an in-tree pile covers.

use layout::{Sites, survey};
use piles::config::render;
use piles::doctor::Finding;
use piles::{CONFIG_FILE, INTENT_FILE, PILE_DIR, join};
use storage::memory::Memory;
use storage::{State, Storage};

use super::{A, B, LAYOUTS};

/// What the layouts find of the working copy's homes.
fn surveyed(m: &Memory) -> Result<Sites, storage::Error> {
    let homes = layout::homes(&m.declarations(&State::Working)?, LAYOUTS);
    survey(m, &homes, LAYOUTS)
}

fn declare(m: &mut Memory, path: &str, id: &str, name: &str, intent: Option<&str>) {
    m.write(&join(path, &[PILE_DIR, CONFIG_FILE]), render(id, name));
    if let Some(text) = intent {
        m.write(&join(path, &[PILE_DIR, INTENT_FILE]), text);
    }
}

/// A repository whose piles are all well, committed.
fn well() -> Memory {
    let mut m = Memory::new();
    declare(&mut m, "/", A, "top", Some("The whole of it.\n"));
    declare(&mut m, "/lib", B, "lib", Some("The parser.\n"));
    m.commit("declare");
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
fn a_key_of_the_other_layout_and_a_path_both_declare_are_found_across_layouts() {
    let mut m = well();
    let head = format!("kind = gitpile\nversion = 1\nid = {A}\n");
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
    m.commit("central");
    let s = surveyed(&m).unwrap();

    assert_eq!(codes_at(&s, "/.pile/piles/named"), ["key-not-in-layout"]);
    assert_eq!(codes_at(&s, "/.pile/piles/twice"), ["path-claimed-twice"]);
    assert_eq!(
        codes_at(&s, "/lib/.pile"),
        ["key-not-in-layout", "path-claimed-twice"]
    );
}

#[test]
fn a_central_folder_moved_into_a_folder_an_in_tree_pile_covers_is_path_gone() {
    // A set that named it would refuse, as two piles would cover one path.
    let mut m = billing();
    m.rename("/billing/pay.rs", "/lib/pay.rs");
    m.rename("/billing/src/bill.rs", "/lib/src/bill.rs");
    assert_eq!(billing_moved_to(&m), None);
}

const C: &str = "cccccccccccccccccccccccccccccccc";

/// A repository with `@billing` declared centrally over `/billing`, its
/// two files committed, beside the piles in the tree.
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
