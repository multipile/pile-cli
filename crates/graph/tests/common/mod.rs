//! What the tests share: rows read as a command reads them.

use graph::{Relations, relations};
use storage::{State, Storage};

/// Every row the repository declares at a state, as a command reads them:
/// its piles located, then the rows of their declarations.
pub fn read(storage: &dyn Storage, at: &State) -> Result<Relations, layout::Error> {
    let found = storage.declarations(at)?;
    Ok(relations(&layout::locate(&found)?.structure, &found))
}
