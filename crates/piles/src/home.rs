//! Where a pile's declarations are kept: its home.
//!
//! A pile has two places. Its path is the subtree it covers, and every
//! question of which pile holds which rests on it. Its home is the folder
//! that holds its declarations: its config, its intent, its `.toml` files
//! and its diagrams. Every reader of a declaration file finds the file's
//! pile through its home, and never from a path of its own making.
//!
//! A layout says where homes are, and which path each covers. There is one
//! so far, the in-tree layout ([`in_tree`]): a home is a `.pile/` folder,
//! and it covers the folder it is in, so `/lib/.pile/` is the home of
//! `/lib`. The first `.pile` in a file's path decides which home holds it,
//! so a `.pile/` inside another is part of the outer one's home.

use storage::Content;

use crate::{CONFIG_FILE, DIAGRAM, DIAGRAMS_DIR, PILE_DIR, ROOT, join};

/// How a repository keeps a pile's declarations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// In a `.pile/` folder in the folder the pile covers.
    InTree,
}

/// The folder that holds a pile's declarations, the path it covers, and
/// the files in it. A home with no config declares no pile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Home {
    pub layout: Layout,
    /// The folder, from the top: `/lib/.pile`.
    pub dir: String,
    /// The subtree it covers, from the top: `/lib`.
    pub path: String,
    /// Every file in it, each named from the top, in the order found.
    pub files: Vec<Content>,
}

impl Home {
    /// The in-tree home of the folder at path, with no files yet:
    /// `/lib/.pile` for `/lib`, and `/.pile` for the top.
    pub fn in_tree(path: &str) -> Home {
        Home {
            layout: Layout::InTree,
            dir: join(path, &[PILE_DIR]),
            path: path.to_string(),
            files: Vec::new(),
        }
    }

    /// Where a file of this name is, from the top: `file("intent.md")` is
    /// `/lib/.pile/intent.md`.
    pub fn file(&self, name: &str) -> String {
        join(&self.dir, &[name])
    }

    /// The file of this name, when the home holds it.
    pub fn get(&self, name: &str) -> Option<&Content> {
        let file = self.file(name);
        self.files.iter().find(|c| c.path == file)
    }

    /// A file's name in the home, when the home holds it:
    /// `/lib/.pile/diagrams/flow.diagram` is `diagrams/flow.diagram`.
    pub fn name_of<'a>(&self, file: &'a str) -> Option<&'a str> {
        name_in(&self.dir, file)
    }

    /// Whether a file, from the top, is in the home.
    pub fn holds(&self, file: &str) -> bool {
        self.name_of(file).is_some()
    }

    /// The name of the diagram a file is, when the home holds it as one:
    /// `/lib/.pile/diagrams/flow.diagram` is `flow`.
    pub fn diagram<'a>(&self, file: &'a str) -> Option<&'a str> {
        diagram_named(self.name_of(file)?)
    }
}

/// A file's name in the home at dir: what follows the folder and a `/`.
pub(crate) fn name_in<'a>(dir: &str, file: &'a str) -> Option<&'a str> {
    file.strip_prefix(dir)?
        .strip_prefix('/')
        .filter(|name| !name.is_empty())
}

/// The name of a diagram, when a file's name in its home is one: a file
/// directly in `diagrams/`, whose name ends in `.diagram`.
fn diagram_named(name: &str) -> Option<&str> {
    let file = name.strip_prefix(DIAGRAMS_DIR)?.strip_prefix('/')?;
    let name = file.strip_suffix(DIAGRAM)?;
    (!name.is_empty() && !name.contains('/')).then_some(name)
}

/// The homes of a repository's declaration files, in the order of the
/// paths they cover, and the configs that declare nothing because they are
/// inside a home.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Homes {
    pub homes: Vec<Home>,
    /// Each config in a `.pile/` folder inside a home, such as
    /// `/a/.pile/b/.pile/config`. It is one of its home's files too: a pile
    /// is a folder of the repository, and a `.pile/` is not one.
    pub nested: Vec<Content>,
}

impl Homes {
    /// The home that holds a file, from the top. None for a file in no
    /// home.
    pub fn of(&self, file: &str) -> Option<&Home> {
        self.homes
            .iter()
            .filter(|h| h.holds(file))
            .max_by_key(|h| h.dir.len())
    }

    /// Whether a file, from the top, is a diagram of one of these homes.
    pub fn is_diagram(&self, file: &str) -> bool {
        self.of(file).and_then(|h| h.diagram(file)).is_some()
    }
}

/// The in-tree homes of these declaration files: one for each `.pile/`
/// folder that holds one, with a config or without. A file in no `.pile/`
/// is in no home.
pub fn in_tree(found: &[Content]) -> Homes {
    let mut homes: Vec<Home> = Vec::new();
    let mut nested = Vec::new();
    for c in found {
        let Some((path, rest)) = split(&c.path) else {
            continue;
        };
        if rest.ends_with(&format!("/{PILE_DIR}/{CONFIG_FILE}")) {
            nested.push(c.clone());
        }
        match homes.iter_mut().find(|h| h.path == path) {
            Some(home) => home.files.push(c.clone()),
            None => {
                let mut home = Home::in_tree(&path);
                home.files.push(c.clone());
                homes.push(home);
            }
        }
    }
    homes.sort_by(|a, b| a.path.cmp(&b.path));
    Homes { homes, nested }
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
