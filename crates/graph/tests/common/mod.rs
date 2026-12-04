//! What the tests share: rows read as a command reads them.

use graph::{Relations, relations};
use storage::{State, Storage};

/// The layouts of a git repository, which the tests read piles in.
pub const LAYOUTS: &[&dyn layout::Layout] = &[&layout::in_tree::InTree, &layout::central::Central];

/// Every row the repository declares at a state, as a command reads them:
/// its piles located, then the rows of their declarations.
/// The storage must answer: only a config that cannot be read fails it.
pub fn read(storage: &dyn Storage, at: &State) -> Result<Relations, piles::Error> {
    let found = layout::read(storage, at, LAYOUTS).expect("the storage answers");
    let structure = piles::structure(&found.homes)?;
    Ok(relations(&structure, &found.files))
}
