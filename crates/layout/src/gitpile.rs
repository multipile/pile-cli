//! The in-tree layout of a git repository: a home is a `.pile/` folder, and
//! it covers the folder it is in, so `/lib/.pile/` is the home of `/lib`.
//! The first `.pile` in a file's path decides which home holds it, so a
//! `.pile/` inside another is part of the outer one's home.

use piles::{CONFIG_FILE, Home, Homes, Layout, PILE_DIR, ROOT, join};
use storage::Content;

/// The in-tree home of the folder at path, with no files yet:
/// `/lib/.pile` for `/lib`, and `/.pile` for the top. Where `pile init`
/// writes a pile it declares.
pub fn home(path: &str) -> Home {
    Home {
        layout: Layout::InTree,
        dir: join(path, &[PILE_DIR]),
        path: path.to_string(),
        files: Vec::new(),
    }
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
