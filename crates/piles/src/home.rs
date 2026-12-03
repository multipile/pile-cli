//! Where a pile's declarations are kept: its home.
//!
//! A pile has two places. Its path is the subtree it covers, and every
//! question of which pile holds which rests on it. Its home is the folder
//! that holds its declarations: its config, its intent, its `.toml` files
//! and its diagrams. Every reader of a declaration file finds the file's
//! pile through its home, and never from a path of its own making.
//!
//! A layout says where homes are, and which path each covers. Here a home
//! is plain data: which layout keeps it, its folder, the path it covers,
//! the name its layout gives it, the folders inside it that it does not
//! hold, and the files it holds. Where a repository keeps its homes, and
//! which of its files each one holds, is crates/layout's to say, and
//! nothing here reads a repository to find them, or knows where a layout
//! keeps a home.

use storage::Content;

use crate::{DIAGRAM, DIAGRAMS_DIR, join, under};

/// How a repository keeps a pile's declarations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// In a `.pile/` folder in the folder the pile covers.
    InTree,
    /// In a folder of its own, named as the pile is, apart from the folder
    /// it covers, whose config says which path it covers.
    Central,
}

impl Layout {
    /// The word a report names the layout by: `in-tree` or `central`.
    pub fn word(self) -> &'static str {
        match self {
            Layout::InTree => "in-tree",
            Layout::Central => "central",
        }
    }
}

/// The folder that holds a pile's declarations, the path it covers, and
/// the files in it. A home with no config declares no pile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Home {
    pub layout: Layout,
    /// The folder, from the top: `/lib/.pile`.
    pub dir: String,
    /// The subtree it covers, from the top: `/lib`. A central home whose
    /// config says no path that can be read covers its own folder, and
    /// nothing else: it declares no pile any command reads.
    pub path: String,
    /// The name its layout gives the pile, where the layout keeps it outside
    /// the config: a central home's folder, `billing` for
    /// `/.pile/piles/billing`. Empty in the tree, where the config says it.
    pub name: String,
    /// The folders inside it, from the top, that it does not hold, because
    /// its layout keeps other homes there: the root's `/.pile` does not
    /// hold `/.pile/piles`. Empty for most homes.
    pub excludes: Vec<String>,
    /// Every file in it, each named from the top, in the order found.
    pub files: Vec<Content>,
}

impl Home {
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
        name_in(&self.dir, &self.excludes, file)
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

/// A file's name in the home at dir: what follows the folder and a `/`,
/// unless it is under one of the folders the home excludes.
pub(crate) fn name_in<'a>(dir: &str, excludes: &[String], file: &'a str) -> Option<&'a str> {
    if excludes.iter().any(|x| under(x, file)) {
        return None;
    }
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
/// paths they cover, the order their configs were found in, and the configs
/// that declare nothing because they are inside a home.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Homes {
    pub homes: Vec<Home>,
    /// Each home's config, from the top, in the order the layout found
    /// them: when more than one cannot be read, the first is the one
    /// [`structure`](crate::structure) names.
    pub configs: Vec<String>,
    /// Each config in a `.pile/` folder inside a home, such as
    /// `/a/.pile/b/.pile/config`. It is one of its home's files too: a pile
    /// is a folder of the repository, and a `.pile/` is not one.
    pub nested: Vec<Content>,
    /// Each declaration file no home holds, from the top: a file directly
    /// in the folder a layout keeps its homes in, such as
    /// `/.pile/piles/README`. Nothing reads it.
    pub unhomed: Vec<String>,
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
