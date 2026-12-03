//! Where a repository keeps its piles' declarations: the first stage of
//! every reading, and the only one that asks the storage anything.
//!
//! A layout says where a repository keeps its homes, the folders that hold
//! its piles' declarations, and which path each home covers. There is one
//! so far, the in-tree layout of a git repository ([`gitpile`]). [`homes`]
//! finds the homes among the declaration files, and [`locate`] hands them
//! to crates/piles, which builds the piles from what they hold. Everything
//! after this stage reads only the homes and their files, never the
//! storage, and never a `.pile/` path of its own making.
//!
//! What is wrong with where a home is belongs here too, and so do the
//! checks that need a revision: [`survey`] examines every home with the
//! checks of a pile on its own, from crates/piles, and adds what only the
//! layout can see.
//!
//! Nothing here writes, and nothing here reads what a config, an intent or
//! a `.toml` file says.

use std::fmt;

use piles::{Homes, Structure};
use storage::{Content, State, Storage};

pub mod gitpile;
mod survey;

pub use survey::survey;

/// Where a repository's piles are: their homes, and the piles they declare.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Located {
    /// Every home, with a config or without, in the order of the paths
    /// they cover.
    pub homes: Homes,
    pub structure: Structure,
}

/// The homes of these declaration files, in every layout there is.
pub fn homes(found: &[Content]) -> Homes {
    gitpile::in_tree(found)
}

/// The homes of these declaration files, and the piles they declare. It
/// fails whole when one config cannot be read, as
/// [`piles::structure`] does. A reader that needs the files too asks the
/// storage for them once, and passes them here.
pub fn locate(found: &[Content]) -> Result<Located, piles::Error> {
    let homes = homes(found);
    let structure = piles::structure(&homes)?;
    Ok(Located { homes, structure })
}

/// Every pile the repository declares at a state: the working copy, where a
/// pile declared a minute ago counts, or a revision.
pub fn discover(storage: &dyn Storage, at: &State) -> Result<Located, Error> {
    Ok(locate(&storage.declarations(at)?)?)
}

/// What stops a repository's piles being read: the storage could not hand
/// over the declaration files, or a pile's config cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The storage could not answer.
    Storage(storage::Error),
    /// The piles could not be read from their homes.
    Piles(piles::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Storage(e) => e.fmt(f),
            Error::Piles(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for Error {}

impl From<storage::Error> for Error {
    fn from(e: storage::Error) -> Error {
        Error::Storage(e)
    }
}

impl From<piles::Error> for Error {
    fn from(e: piles::Error) -> Error {
        Error::Piles(e)
    }
}

#[cfg(test)]
mod tests;
