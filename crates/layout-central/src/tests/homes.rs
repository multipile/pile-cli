//! The central homes of a repository, and the piles they declare.

use layout::{Located, locate, read};
use piles::config;
use storage::State;
use storage::memory::Memory;

use super::super::*;

/// The central layout alone, as a repository that keeps every pile
/// centrally is read.
const LAYOUTS: &[&dyn Layout] = &[&Central];

const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const E: &str = "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee";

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
        render(config::KIND, id, path),
    );
}

#[test]
fn a_central_home_is_named_by_its_folder_and_covers_its_in_repo_path() {
    let mut m = Memory::new();
    central(&mut m, "billing", E, "/services/billing");
    m.write("/.pile/piles/billing/intent.md", "Billing.\n");
    m.write("/.pile/piles/billing/links.toml", "");
    m.write("/.pile/piles/billing/notes.md", "");
    m.write("/.pile/piles/README.md", "");
    let found = located(&m, &State::Working).unwrap();
    let dirs: Vec<&str> = found.homes.homes.iter().map(|h| h.dir.as_str()).collect();
    assert_eq!(dirs, ["/.pile/piles/billing"]);
    let home = &found.homes.homes[0];
    assert_eq!(
        (home.dir.as_str(), home.path.as_str(), home.name.as_deref()),
        ("/.pile/piles/billing", "/services/billing", Some("billing"))
    );
    assert_eq!(home.files.len(), 4);
    // A file directly in .pile/piles/ is in no home.
    assert_eq!(found.homes.unhomed, ["/.pile/piles/README.md"]);
    let s = found.structure;
    let billing = s.find("/services/billing").unwrap();
    assert_eq!(billing.name, "billing");
    assert_eq!(*billing.layout, WORDS);
    assert_eq!(billing.intent.as_deref(), Some("Billing.\n"));
    assert_eq!(s.unread_in(billing), ["/.pile/piles/billing/notes.md"]);
    assert_eq!(
        s.home_of("/.pile/piles/billing/links.toml")
            .map(|p| p.path.as_str()),
        Some("/services/billing")
    );
    assert_eq!(
        s.owner("/services/billing/src/a.rs").unwrap().name,
        "billing"
    );
}

#[test]
fn a_central_pile_with_no_path_or_no_name_is_refused() {
    let mut m = Memory::new();
    m.write(
        "/.pile/piles/billing/config",
        format!("kind = gitpile\nversion = 1\nid = {A}\nin-repo-path = /billing\n"),
    );
    let err = located(&m, &State::Working).unwrap_err();
    assert!(err.to_string().contains("begins with /"), "{err}");

    let mut m = Memory::new();
    central(&mut m, "Billing", A, "/billing");
    let err = located(&m, &State::Working).unwrap_err();
    assert!(
        err.to_string().contains("its home's folder is not a name"),
        "{err}"
    );
}

#[test]
fn a_central_pile_s_history_holds_its_home_and_its_path() {
    let mut m = Memory::new();
    central(&mut m, "billing", E, "/services/billing");
    let s = located(&m, &State::Working).unwrap().structure;
    let billing = s.history_of(s.find("/services/billing").unwrap());
    assert!(billing.holds("/.pile/piles/billing/intent.md"));
    assert!(billing.holds("/services/billing/a.rs"));
    assert_eq!(
        s.changed("/.pile/piles/billing/intent.md")
            .map(|p| p.path.as_str()),
        Some("/services/billing")
    );
}
