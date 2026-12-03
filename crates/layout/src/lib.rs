//! Where a repository keeps its piles' declarations: the first stage of
//! every reading, and the only one that asks the storage anything.
//!
//! A layout says where a repository keeps its homes, the folders that hold
//! its piles' declarations, and which path each home covers. A git
//! repository has two ([`gitpile`]): in the tree, a `.pile/` in each folder
//! a pile covers, and centrally, a folder of `/.pile/piles/` for each pile.
//! A repository may mix them. [`homes`] finds the homes of both among the
//! declaration files. Everything after this
//! stage reads only the homes and their files, never the storage, and
//! never a `.pile/` path of its own making.
//!
//! [`read`] asks the storage for a state's declaration files once, and
//! finds their homes: a command reads a state with it, and hands the homes
//! to crates/piles ([`piles::structure`]), which builds the piles from what
//! they hold, and to each later stage it needs. [`locate`] does both of
//! the steps after the storage at once, for declaration files already in
//! hand.
//!
//! What is wrong with where a home is belongs here too, and so do the
//! checks that need a revision: [`survey`] says what only the layout can
//! see of each home. It returns its own findings, and runs none of the
//! checks of a pile on its own, which are crates/piles'.
//!
//! Nothing here writes, and nothing here reads what a config, an intent or
//! a `.toml` file says.

use piles::{Homes, Structure};
use storage::{Content, State, Storage};

pub mod gitpile;
mod survey;

pub use survey::{Site, Sites, survey};

/// Where a repository's piles are: their homes, and the piles they declare.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Located {
    /// Every home, with a config or without, in the order of the paths
    /// they cover.
    pub homes: Homes,
    pub structure: Structure,
}

/// A state's declaration files, and their homes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declarations {
    /// Every declaration file, from the top, in the order the storage
    /// found them.
    pub files: Vec<Content>,
    /// Their homes, in every layout there is, as [`homes`] finds them.
    pub homes: Homes,
}

/// Asks the storage once for the declaration files at a state, and finds
/// their homes. It reads no config: the piles are built from the homes
/// later, by whoever needs them ([`piles::structure`]).
pub fn read(storage: &dyn Storage, at: &State) -> Result<Declarations, storage::Error> {
    let files = storage.declarations(at)?;
    let homes = homes(&files);
    Ok(Declarations { files, homes })
}

/// The homes of these declaration files, in every layout there is, in the
/// order of the paths they cover, two homes of one path by their folders.
pub fn homes(found: &[Content]) -> Homes {
    let in_tree = gitpile::in_tree(found);
    let central = gitpile::central(found);
    let mut homes = in_tree.homes;
    homes.extend(central.homes);
    homes.sort_by(|a, b| a.path.cmp(&b.path).then_with(|| a.dir.cmp(&b.dir)));
    // The configs in the order they were found, whichever layout keeps
    // them, so the first that cannot be read is the one named.
    let mut configs = Vec::new();
    for c in found {
        if in_tree.configs.contains(&c.path) || central.configs.contains(&c.path) {
            configs.push(c.path.clone());
        }
    }
    let mut nested = in_tree.nested;
    nested.extend(central.nested);
    Homes {
        homes,
        configs,
        nested,
        unhomed: central.unhomed,
    }
}

/// The homes of these declaration files, and the piles they declare. It
/// fails whole when one config cannot be read, as
/// [`piles::structure`] does. A reader that needs the files too asks
/// [`read`] for them once, and passes them here.
pub fn locate(found: &[Content]) -> Result<Located, piles::Error> {
    let homes = homes(found);
    let structure = piles::structure(&homes)?;
    Ok(Located { homes, structure })
}

#[cfg(test)]
mod tests;
