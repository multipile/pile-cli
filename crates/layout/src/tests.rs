//! The homes of a repository, and the piles they declare, read from
//! repositories held in memory.

use piles::{CONFIG_FILE, Home, Homes, INTENT_FILE, PILE_DIR, Pile, ROOT, config, join};
use storage::memory::Memory;
use storage::{Content, FileKind, State};

use super::*;

/// The layouts of a git repository, in the order the command line asks
/// them.
pub(crate) const LAYOUTS: &[&dyn Layout] = &[&in_tree::InTree, &central::Central];

/// The in-tree homes of these files, read beside the central layout.
fn in_tree(found: &[Content]) -> Homes {
    in_tree::InTree.find(found, central::Central.reserves(), &keys(LAYOUTS))
}

/// The in-tree home of the folder at path, read beside the central layout.
fn in_tree_home(path: &str) -> Home {
    in_tree::home(path, central::Central.reserves())
}

const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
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

fn paths(piles: &[&Pile]) -> Vec<String> {
    piles.iter().map(|p| p.path.clone()).collect()
}

#[test]
fn every_config_is_a_pile_and_every_file_but_a_toml_one_is_unread() {
    let s = located(&repository(), &State::Working).unwrap().structure;
    assert_eq!(paths(&s.ordered()), ["/", "/lib", "/lib-v2", "/lib/sub"]);
    // A .toml file is a declaration crates/graph reads, so it is not unread.
    assert_eq!(s.unread, ["/.pile/tasks.json", "/lib/.pile/notes.md"]);
    assert_eq!(
        s.unread_in(s.find("/lib").unwrap()),
        ["/lib/.pile/notes.md"]
    );
    assert_eq!(s.unread_in(s.find("/").unwrap()), ["/.pile/tasks.json"]);
    let lib = s.find("/lib").unwrap();
    assert_eq!(lib.headline(), "The parser.");
    assert_eq!((lib.name.as_str(), lib.id.as_str()), ("lib", B));
    assert_eq!(s.find("/").unwrap().intent, None);
}

#[test]
fn a_config_that_cannot_be_read_refuses_every_pile() {
    let mut m = repository();
    m.write("/lib/.pile/config", "kind = gitpile\n");
    let err = located(&m, &State::Working).unwrap_err();
    assert_eq!(
        err,
        piles::Error::Config {
            file: "/lib/.pile/config".into(),
            why: config::Refused {
                line: None,
                why: "it names no version".into()
            }
        }
    );
    assert_eq!(err.to_string(), ":/lib/.pile/config: it names no version");
}

#[test]
fn a_pile_directory_with_no_config_declares_nothing() {
    let mut m = Memory::new();
    m.write("/x/.pile/intent.md", "Why.\n");
    let s = located(&m, &State::Working).unwrap().structure;
    assert!(s.is_empty());
    assert_eq!(s.unread, ["/x/.pile/intent.md"]);
}

#[test]
fn piles_are_read_at_a_revision_as_it_recorded_them() {
    let mut m = repository();
    let r = m.commit("declare");
    m.remove("/lib-v2/.pile/config");
    declare(&mut m, "/new", A, "new");
    let then = located(&m, &State::At(r)).unwrap().structure;
    let now = located(&m, &State::Working).unwrap().structure;
    assert!(then.find("/lib-v2").is_some() && then.find("/new").is_none());
    assert!(now.find("/lib-v2").is_none() && now.find("/new").is_some());
}

/// Declaration files, as the storage would find them.
fn found(paths: &[&str]) -> Vec<Content> {
    paths
        .iter()
        .map(|p| Content {
            path: p.to_string(),
            kind: FileKind::File,
            bytes: if p.ends_with(CONFIG_FILE) {
                config::render(A, "").into_bytes()
            } else {
                b"Why.\n".to_vec()
            },
        })
        .collect()
}

fn names_in(h: &Home) -> Vec<&str> {
    h.files.iter().filter_map(|c| h.name_of(&c.path)).collect()
}

#[test]
fn each_pile_directory_is_a_home_that_covers_the_directory_it_is_in() {
    let homes = in_tree(&found(&[
        "/lib/sub/.pile/config",
        "/.pile/config",
        "/lib/.pile/config",
        "/lib/.pile/intent.md",
    ]));
    let at: Vec<(&str, &str)> = homes
        .homes
        .iter()
        .map(|h| (h.path.as_str(), h.dir.as_str()))
        .collect();
    assert_eq!(
        at,
        [
            ("/", "/.pile"),
            ("/lib", "/lib/.pile"),
            ("/lib/sub", "/lib/sub/.pile")
        ]
    );
    let lib = &homes.homes[1];
    assert_eq!(*lib.layout, in_tree::WORDS);
    assert_eq!(names_in(lib), ["config", "intent.md"]);
    assert_eq!(lib.file(INTENT_FILE), "/lib/.pile/intent.md");
    assert!(lib.get(INTENT_FILE).is_some() && lib.get("links.toml").is_none());
    // /lib's home does not hold the files of the pile inside it.
    assert!(!lib.holds("/lib/sub/.pile/config"));
    assert!(!lib.holds("/lib/.pile"));
    assert!(homes.nested.is_empty());
    // The configs keep the order they were found in, which names the first
    // that cannot be read.
    assert_eq!(
        homes.configs,
        [
            "/lib/sub/.pile/config",
            "/.pile/config",
            "/lib/.pile/config"
        ]
    );

    let s = locate(&found(&["/.pile/config", "/lib/.pile/config"]), LAYOUTS)
        .unwrap()
        .structure;
    assert_eq!(s.find("/").unwrap().home, "/.pile");
    assert_eq!(s.find("/lib").unwrap().config_path(), "/lib/.pile/config");
}

#[test]
fn a_config_inside_a_pile_directory_is_in_the_outer_home_and_declares_nothing() {
    let files = found(&["/a/.pile/config", "/a/.pile/b/.pile/config"]);
    let homes = in_tree(&files);
    assert_eq!(homes.homes.len(), 1);
    assert_eq!(names_in(&homes.homes[0]), ["config", "b/.pile/config"]);
    let nested: Vec<&str> = homes.nested.iter().map(|c| c.path.as_str()).collect();
    assert_eq!(nested, ["/a/.pile/b/.pile/config"]);

    let s = locate(&files, LAYOUTS).unwrap().structure;
    assert_eq!(paths(&s.ordered()), ["/a"]);
    assert_eq!(s.unread, ["/a/.pile/b/.pile/config"]);
    let pile = |f: &str| s.home_of(f).map(|p| p.path.as_str());
    assert_eq!(pile("/a/.pile/b/.pile/config"), Some("/a"));
}

#[test]
fn a_toml_file_anywhere_in_a_home_is_its_piles_and_read() {
    let files = found(&[
        "/.pile/config",
        "/.pile/x/.pile/types.toml",
        "/a/.pile/config",
        "/a/.pile/sub/links.toml",
        "/b/.pile/links.toml",
    ]);
    let s = locate(&files, LAYOUTS).unwrap().structure;
    let pile = |f: &str| s.home_of(f).map(|p| p.path.as_str());
    assert_eq!(pile("/a/.pile/sub/links.toml"), Some("/a"));
    assert_eq!(pile("/.pile/x/.pile/types.toml"), Some("/"));
    // /b/.pile/ declares no pile, and the root's home does not hold it.
    assert_eq!(pile("/b/.pile/links.toml"), None);
    assert_eq!(pile("/a/src/main.rs"), None);
    assert!(s.unread.is_empty());
}

#[test]
fn an_intent_with_no_config_is_a_home_that_declares_no_pile() {
    let files = found(&["/x/.pile/intent.md"]);
    let homes = in_tree(&files);
    assert_eq!(homes.homes.len(), 1);
    assert_eq!(homes.homes[0].path, "/x");
    assert!(homes.homes[0].get(CONFIG_FILE).is_none());
    let s = locate(&files, LAYOUTS).unwrap().structure;
    assert!(s.is_empty() && s.home_of("/x/.pile/intent.md").is_none());
    assert_eq!(s.unread, ["/x/.pile/intent.md"]);
}

#[test]
fn a_file_nothing_reads_is_unread_in_the_home_that_holds_it() {
    let files = found(&[
        "/.pile/config",
        "/.pile/tasks.json",
        "/lib/.pile/config",
        "/lib/.pile/intent.md",
        "/lib/.pile/notes/today.md",
        "/lib/.pile/diagrams/flow.diagram",
    ]);
    let s = locate(&files, LAYOUTS).unwrap().structure;
    let lib = s.find("/lib").unwrap();
    assert_eq!(lib.intent.as_deref(), Some("Why.\n"));
    // A diagram is read by crates/diagrams, not here.
    assert_eq!(
        s.unread_in(lib),
        [
            "/lib/.pile/diagrams/flow.diagram",
            "/lib/.pile/notes/today.md"
        ]
    );
    assert_eq!(s.unread_in(s.find("/").unwrap()), ["/.pile/tasks.json"]);
}

#[test]
fn a_diagram_is_a_file_directly_in_its_homes_diagrams_folder() {
    let homes = in_tree(&found(&[
        "/lib/.pile/config",
        "/lib/.pile/diagrams/flow.diagram",
        "/lib/.pile/diagrams/old/flow.diagram",
        "/lib/.pile/diagrams/notes.md",
        "/lib/.pile/sub/.pile/diagrams/flow.diagram",
        "/x/.pile/diagrams/flow.diagram",
    ]));
    let lib = homes.of("/lib/.pile/diagrams/flow.diagram").unwrap();
    assert_eq!(
        (lib.dir.as_str(), lib.path.as_str()),
        ("/lib/.pile", "/lib")
    );
    assert_eq!(
        lib.diagram("/lib/.pile/diagrams/flow.diagram"),
        Some("flow")
    );
    // Not one in a folder of diagrams/, nor one in a .pile/ inside a home.
    assert_eq!(lib.diagram("/lib/.pile/diagrams/old/flow.diagram"), None);
    assert_eq!(lib.diagram("/lib/.pile/diagrams/notes.md"), None);
    assert!(!homes.is_diagram("/lib/.pile/sub/.pile/diagrams/flow.diagram"));
    // A home with no config holds a diagram too.
    assert!(homes.is_diagram("/x/.pile/diagrams/flow.diagram"));
    // A file in no home is no diagram, and another home's is not lib's.
    assert!(!homes.is_diagram("/y/diagrams/flow.diagram"));
    assert_eq!(lib.diagram("/x/.pile/diagrams/flow.diagram"), None);
}

#[test]
fn a_folder_named_like_a_home_is_not_in_it() {
    let lib = in_tree_home("/lib");
    assert!(lib.holds("/lib/.pile/x"));
    assert!(!lib.holds("/lib/.pile-old/x"));
    assert!(!lib.holds("/lib/.pile"));
    assert!(!lib.holds("/lib/.pile/"));
    let top = in_tree_home(ROOT);
    assert_eq!(top.dir, "/.pile");
    assert!(top.holds("/.pile/config") && !top.holds("/.piles/config"));
}

#[test]
fn of_two_configs_that_cannot_be_read_the_first_found_is_named() {
    let broken = |path: &str| Content {
        path: path.to_string(),
        kind: FileKind::File,
        bytes: b"kind = gitpile\n".to_vec(),
    };
    let err = locate(
        &[broken("/z/.pile/config"), broken("/a/.pile/config")],
        LAYOUTS,
    )
    .unwrap_err();
    assert!(err.to_string().starts_with(":/z/.pile/config"), "{err}");
}

/// A central config for the pile covering path.
fn central(m: &mut Memory, name: &str, id: &str, path: &str) {
    m.write(
        &format!("/.pile/piles/{name}/config"),
        central::render(config::KIND, id, path),
    );
}

#[test]
fn a_central_home_is_named_by_its_folder_and_covers_its_in_repo_path() {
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
        .find(|h| *h.layout == central::WORDS)
        .unwrap();
    assert_eq!(
        (home.dir.as_str(), home.path.as_str(), home.name.as_deref()),
        ("/.pile/piles/billing", "/services/billing", Some("billing"))
    );
    assert_eq!(home.files.len(), 4);
    let s = found.structure;
    let billing = s.find("/services/billing").unwrap();
    assert_eq!(billing.name, "billing");
    assert_eq!(*billing.layout, central::WORDS);
    assert_eq!(billing.intent.as_deref(), Some("Billing.\n"));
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
    let homes = crate::homes(&m.declarations(&State::Working).unwrap(), LAYOUTS);
    let dirs: Vec<&str> = homes.homes.iter().map(|h| h.dir.as_str()).collect();
    assert_eq!(dirs, ["/.pile/piles/billing"]);
}

#[test]
fn a_central_pile_with_no_path_or_no_name_is_refused_and_one_path_declared_twice_too() {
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
fn a_central_pile_s_history_holds_its_home_and_the_root_s_does_not() {
    let mut m = repository();
    central(
        &mut m,
        "billing",
        "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee",
        "/services/billing",
    );
    let s = located(&m, &State::Working).unwrap().structure;
    let billing = s.history_of(s.find("/services/billing").unwrap());
    assert!(billing.holds("/.pile/piles/billing/intent.md"));
    assert!(billing.holds("/services/billing/a.rs"));
    let root = s.history_of(s.find(ROOT).unwrap());
    assert!(!root.holds("/.pile/piles/billing/intent.md"));
    assert!(root.holds("/.pile/intent.md"));
    assert_eq!(
        s.changed("/.pile/piles/billing/intent.md")
            .map(|p| p.path.as_str()),
        Some("/services/billing")
    );
}
