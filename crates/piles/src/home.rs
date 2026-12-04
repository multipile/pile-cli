//! Where a pile's declarations are kept: its home.
//!
//! A pile has two places. Its path is the subtree it covers, and every
//! question of which pile holds which rests on it. Its home is the folder
//! that holds its declarations: its config, its intent, its `.toml` files
//! and its diagrams. Every reader of a declaration file finds the file's
//! pile through its home, and never from a path of its own making.
//!
//! A layout says where homes are, and which path each covers. Here a home
//! is plain data: the words its layout names it by, its folder, the path
//! it covers and the path its config declares, the name its layout gives
//! it, the folders inside it that it does not hold, and the files it
//! holds. Nothing here asks which layout keeps a home, or knows which
//! layouts there are: what differs from layout to layout is in the data.
//! Where a repository keeps its homes, and which of its files each one
//! holds, is the layouts' to say, each a crate beside crates/layout, and
//! nothing here reads a repository to find them.

use storage::Content;

use crate::{DIAGRAM, DIAGRAMS_DIR, join, under};

/// What a pile's own checks say of the layout that keeps it: plain words
/// its layout supplies, so that nothing here asks which layout keeps a
/// home. Every home, and every pile and row read from one, carries its
/// layout's. Whatever else a message says of a layout, its layout says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Words {
    /// The layout's name, as a report names it and as the command line
    /// finds the layout by.
    pub name: &'static str,
    /// What copying copies a config with, in "copying a … copies its
    /// config": `subtree`, `pile's home`.
    pub copied: &'static str,
    /// The command that declares a pile of the layout again, run in the
    /// directory it covers, with `{name}` for its name.
    pub declare: &'static str,
}

/// The words of a layout made up for the tests, whose homes are a
/// `.pile/` in the directory each covers. Nothing here knows a real one.
#[cfg(test)]
pub(crate) static TESTED: Words = Words {
    name: "tested",
    copied: "subtree",
    declare: "pile init",
};

impl Words {
    /// The command that declares the pile named name again in this layout.
    pub fn declare(&self, name: &str) -> String {
        self.declare.replace("{name}", name)
    }
}

/// The folder that holds a pile's declarations, the path it covers, and
/// the files in it. A home with no config declares no pile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Home {
    /// How its layout names it.
    pub layout: &'static Words,
    /// The folder, from the top: `/lib/.pile`.
    pub dir: String,
    /// The subtree it covers, from the top: `/lib`. A home its layout
    /// cannot place covers its own folder, and nothing else: it declares
    /// no pile any command reads.
    pub path: String,
    /// The path its config declares, as its layout reads it, when it has a
    /// config that says one the layout can take: the path doctor finds two
    /// homes declaring. None for a home with no config.
    pub claims: Option<String>,
    /// The name its layout gives the pile, where the layout keeps it
    /// outside the config, such as in the name of the home's folder. None
    /// where the config says it.
    pub name: Option<String>,
    /// Why its layout cannot take the pile its config declares, when the
    /// config reads: a name or a path the layout says is none. Every
    /// reader but doctor refuses it as a config that cannot be read, and
    /// doctor hears why from the layout.
    pub refused: Option<crate::config::Refused>,
    /// The folders inside it, from the top, that it does not hold, because
    /// its layout keeps other homes there: the root's `/.pile` does not
    /// hold the folder another layout keeps its homes in. Empty for most
    /// homes.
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
    /// in the folder a layout keeps its homes in. Nothing reads it.
    pub unhomed: Vec<String>,
    /// The keys the layouts keep in a config besides the four every
    /// config reads, which every config of these homes is read with.
    pub keys: crate::config::Keys,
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
