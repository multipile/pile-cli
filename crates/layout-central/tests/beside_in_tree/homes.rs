//! The homes of a repository that keeps piles in both layouts, and the
//! piles they declare: the central homes are none of the root's, and one
//! path declared in both is refused.

use layout::{Located, locate, read};
use piles::{CONFIG_FILE, PILE_DIR, ROOT, config, join};
use storage::memory::Memory;
use storage::{State, Storage};

use super::{A, B, LAYOUTS};

const C: &str = "cccccccccccccccccccccccccccccccc";
const D: &str = "dddddddddddddddddddddddddddddddd";

fn declare(m: &mut Memory, path: &str, id: &str, name: &str) {
    let file = join(path, &[PILE_DIR, CONFIG_FILE]);
    m.write(&file, config::render(id, name));
}

/// /, /lib, /lib/sub, /lib-v2.
fn repository() -> Memory {
    let mut m = Memory::new();
    declare(&mut m, "/", A, "top");
    declare(&mut m, "/lib", B, "lib");
    declare(&mut m, "/lib/sub", C, "");
    declare(&mut m, "/lib-v2", D, "v2");
    m.write("/lib/.pile/intent.md", "# /lib\n\nThe parser.\n");
    m.write("/lib/.pile/links.toml", "");
    m.write("/lib/.pile/notes.md", "");
    m.write("/.pile/tasks.json", "");
    m
}

/// The homes and piles at a state, read as a command reads them: the
/// declaration files once, then the piles from their homes.
fn located(m: &Memory, at: &State) -> Result<Located, piles::Error> {
    let found = read(m, at, LAYOUTS).unwrap();
    let structure = piles::structure(&found.homes)?;
    assert_eq!(locate(&found.files, LAYOUTS)?.structure, structure);
    Ok(Located {
        homes: found.homes,
        structure,
    })
}

/// A central config for the pile covering path.
fn central(m: &mut Memory, name: &str, id: &str, path: &str) {
    m.write(
        &format!("/.pile/piles/{name}/config"),
        layout_central::render(config::KIND, id, path),
    );
}

#[test]
fn a_central_home_s_files_are_its_own_and_none_of_the_root_s() {
    let mut m = repository();
    central(
        &mut m,
        "billing",
        "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee",
        "/services/billing",
    );
    m.write("/.pile/piles/billing/intent.md", "Billing.\n");
    m.write("/.pile/piles/billing/links.toml", "");
    m.write("/.pile/piles/billing/notes.md", "");
    m.write("/.pile/piles/README.md", "");
    let found = located(&m, &State::Working).unwrap();
    let home = found
        .homes
        .homes
        .iter()
        .find(|h| *h.layout == layout_central::WORDS)
        .unwrap();
    assert_eq!(home.files.len(), 4);
    let s = found.structure;
    let billing = s.find("/services/billing").unwrap();
    // Its files are its own, and none of them the root's: the root's
    // .pile/ holds nothing under .pile/piles/.
    assert_eq!(s.unread_in(billing), ["/.pile/piles/billing/notes.md"]);
    assert_eq!(s.unread_in(s.find(ROOT).unwrap()), ["/.pile/tasks.json"]);
    assert_eq!(
        s.home_of("/.pile/piles/billing/links.toml")
            .map(|p| p.path.as_str()),
        Some("/services/billing")
    );
    // It is a pile of the one tree, by its path.
    assert_eq!(
        s.parent("/services/billing").map(|p| p.path.as_str()),
        Some(ROOT)
    );
    assert_eq!(
        s.owner("/services/billing/src/a.rs").unwrap().name,
        "billing"
    );
}

#[test]
fn a_root_pile_directory_that_holds_only_central_homes_is_no_home() {
    let mut m = Memory::new();
    central(&mut m, "billing", A, "/billing");
    let homes = layout::homes(&m.declarations(&State::Working).unwrap(), LAYOUTS);
    let dirs: Vec<&str> = homes.homes.iter().map(|h| h.dir.as_str()).collect();
    assert_eq!(dirs, ["/.pile/piles/billing"]);
}

#[test]
fn one_path_declared_centrally_and_in_the_tree_is_refused() {
    let mut m = Memory::new();
    central(&mut m, "billing", A, "/billing");
    declare(&mut m, "/billing", B, "");
    assert_eq!(
        located(&m, &State::Working).unwrap_err(),
        piles::Error::DeclaredTwice {
            path: "/billing".into(),
            homes: vec!["/.pile/piles/billing".into(), "/billing/.pile".into()],
        }
    );
}

#[test]
fn the_root_s_history_does_not_hold_a_central_home() {
    let mut m = repository();
    central(
        &mut m,
        "billing",
        "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee",
        "/services/billing",
    );
    let s = located(&m, &State::Working).unwrap().structure;
    let root = s.history_of(s.find(ROOT).unwrap());
    assert!(!root.holds("/.pile/piles/billing/intent.md"));
    assert!(root.holds("/.pile/intent.md"));
}
