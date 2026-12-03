//! The two layouts of a git repository.
//!
//! In the tree, a home is a `.pile/` folder, and it covers the folder it is
//! in, so `/lib/.pile/` is the home of `/lib`. The first `.pile` in a file's
//! path decides which home holds it, so a `.pile/` inside another is part
//! of the outer one's home. Its config says the pile's name.
//!
//! Centrally, a home is a folder of `/.pile/piles/`, and the folder's name
//! is the pile's: `/.pile/piles/billing/` is the home of `@billing`. Its
//! config says the path it covers, in its `in-repo-path`, which is the one
//! key of a config a layout reads. `/.pile/piles/` is reserved for it, so
//! the in-tree layout reads nothing there, and the root's `.pile/` may hold
//! it without being a pile.
//!
//! Both give the same homes, holding the same files, and everything after
//! this reads them alike.

use piles::{CONFIG_FILE, Home, Homes, Layout, PILE_DIR, ROOT, join, under};

/// Where the central layout keeps its homes, one folder for each pile,
/// named as the pile is: `/.pile/piles/billing`. The folder is reserved:
/// the root's `.pile/` excludes it, and may hold it without being a pile
/// itself.
pub const CENTRAL_DIR: &str = "/.pile/piles";
use storage::Content;

/// The in-tree home of the folder at path, with no files yet:
/// `/lib/.pile` for `/lib`, and `/.pile` for the top. Where `pile init`
/// writes a pile it declares. The top's excludes [`CENTRAL_DIR`], which
/// holds the central homes.
pub fn home(path: &str) -> Home {
    Home {
        layout: Layout::InTree,
        dir: join(path, &[PILE_DIR]),
        path: path.to_string(),
        name: String::new(),
        excludes: if path == ROOT {
            vec![CENTRAL_DIR.to_string()]
        } else {
            Vec::new()
        },
        files: Vec::new(),
    }
}

/// The central home of the pile named name, covering path, with no files
/// yet: `/.pile/piles/billing` for `billing`. Where `pile init --central`
/// writes a pile it declares.
pub fn central_home(name: &str, path: &str) -> Home {
    Home {
        layout: Layout::Central,
        dir: join(CENTRAL_DIR, &[name]),
        path: path.to_string(),
        name: name.to_string(),
        excludes: Vec::new(),
        files: Vec::new(),
    }
}

/// The central homes of these declaration files: one for each folder of
/// `/.pile/piles/` that holds one, with a config or without. A file
/// directly in `/.pile/piles/` is in no home, and is unhomed.
///
/// A home covers the path its config's `in-repo-path` says. Where the
/// config is not there, does not read, or says no path, the home covers
/// its own folder: crates/piles refuses such a pile, and doctor says why.
pub(crate) fn central(found: &[Content]) -> Homes {
    let mut homes: Vec<Home> = Vec::new();
    let mut configs = Vec::new();
    let mut nested = Vec::new();
    let mut unhomed = Vec::new();
    for c in found {
        if !under(CENTRAL_DIR, &c.path) {
            continue;
        }
        let rest = c
            .path
            .strip_prefix(&format!("{CENTRAL_DIR}/"))
            .unwrap_or("");
        let Some((name, inner)) = rest.split_once('/') else {
            unhomed.push(c.path.clone());
            continue;
        };
        if inner == CONFIG_FILE {
            configs.push(c.path.clone());
        } else if format!("/{inner}").ends_with(&format!("/{PILE_DIR}/{CONFIG_FILE}")) {
            nested.push(c.clone());
        }
        match homes.iter_mut().find(|h| h.name == name) {
            Some(found) => found.files.push(c.clone()),
            None => {
                let dir = join(CENTRAL_DIR, &[name]);
                let mut found = central_home(name, &dir);
                found.files.push(c.clone());
                homes.push(found);
            }
        }
    }
    for home in &mut homes {
        if let Some(path) = covers(home) {
            home.path = path;
        }
    }
    Homes {
        homes,
        configs,
        nested,
        unhomed,
    }
}

/// The path a central home's config says it covers, when it has a config
/// that reads and says one.
pub(crate) fn covers(home: &Home) -> Option<String> {
    let config = home.get(CONFIG_FILE)?;
    piles::config::parse(&config.bytes)
        .ok()?
        .central_path()
        .ok()
}

/// The in-tree homes of these declaration files: one for each `.pile/`
/// folder that holds one, with a config or without. A file in no `.pile/`
/// is in no home. Every reader asks [`crate::homes`], which holds every
/// layout, and not this.
pub(crate) fn in_tree(found: &[Content]) -> Homes {
    let mut homes: Vec<Home> = Vec::new();
    let mut configs = Vec::new();
    let mut nested = Vec::new();
    for c in found {
        // The central layout's, and none of the root's.
        if under(CENTRAL_DIR, &c.path) {
            continue;
        }
        let Some((path, rest)) = split(&c.path) else {
            continue;
        };
        if rest == CONFIG_FILE {
            configs.push(c.path.clone());
        } else if rest.ends_with(&format!("/{PILE_DIR}/{CONFIG_FILE}")) {
            nested.push(c.clone());
        }
        match homes.iter_mut().find(|h| h.path == path) {
            Some(found) => found.files.push(c.clone()),
            None => {
                let mut found = home(&path);
                found.files.push(c.clone());
                homes.push(found);
            }
        }
    }
    homes.sort_by(|a, b| a.path.cmp(&b.path));
    Homes {
        homes,
        configs,
        nested,
        unhomed: Vec::new(),
    }
}

/// The folder whose `.pile/` holds a declaration file, and what is after
/// it: `/a/.pile/b/c` is in `/a`, as `b/c`. The first `.pile` decides, so a
/// `.pile/` inside another belongs to the outer one.
fn split(path: &str) -> Option<(String, String)> {
    let at = path.find(&format!("/{PILE_DIR}/"))?;
    let dir = if at == 0 {
        ROOT.to_string()
    } else {
        path[..at].to_string()
    };
    Some((dir, path[at + PILE_DIR.len() + 2..].to_string()))
}
