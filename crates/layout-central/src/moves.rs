//! Where git's moves of files say a folder went: how a central pile whose
//! path is gone finds the folder again. Only the central layout asks it,
//! since only a central pile's folder can move away from its home.

use std::collections::BTreeMap;

use piles::under;
use storage::{Change, ChangeKind, File, Revision, State, Storage, Subtree};

/// The changes between two ends, as the storage answered them, so that two
/// gone paths that look between the same ends ask once. The first end is a
/// revision, and the second one too, or the working copy for None.
pub type Moves = BTreeMap<(Revision, Option<Revision>), Vec<Change>>;

/// How many moves of one folder, one after another, are followed before the
/// lookup gives up.
const FOLLOWED: usize = 8;

/// Where git saw the folder at old, a path no file git sees is under any
/// more, move to, whether the move is committed or not, and followed
/// through each move after it to where the files are now. None when git
/// saw no move, or when the folder's files went to more than one place or
/// into a folder that had files already. Whether a central pile can cover
/// where they went is the layout's to say.
///
/// The storage decides which change is a move: git pairs a deleted file
/// with an added one when they are alike enough. A move is read where it
/// was made, so the edits after it do not hide it: a file much changed in
/// the very change that moved it is a deletion and an addition, and is not
/// counted. A folder moved without git, and not yet added, is deleted
/// files and untracked ones, and is no move either.
pub fn folder_now(
    storage: &dyn Storage,
    old: &str,
    seen: &[File],
    moves: &mut Moves,
) -> Result<Option<String>, storage::Error> {
    let mut at = old.to_string();
    for _ in 0..FOLLOWED {
        let Some((new, committed)) = moved_once(storage, &at, moves)? else {
            return Ok(None);
        };
        if seen.iter().any(|f| under(&new, &f.path)) {
            return Ok(Some(new));
        }
        // Moved in a commit, and gone from there since: moved again, or
        // removed, which the next look says.
        if !committed {
            return Ok(None);
        }
        at = new;
    }
    Ok(None)
}

/// One move of the folder at old, which no file is under at the working
/// copy's end: where it went, and whether a commit moved it. The newest
/// revision that changed the path says which. When it still had files
/// there, the move is in the working copy, and is read from it to the
/// working copy. When it had none, it is the commit that emptied the path,
/// and the move is read from the revision before it to it alone, where git
/// pairs the files exactly and the diff is small.
fn moved_once(
    storage: &dyn Storage,
    old: &str,
    moves: &mut Moves,
) -> Result<Option<(String, bool)>, storage::Error> {
    let changed = storage.history(&Subtree::new(old), None, Some(2))?;
    let mut revisions = changed.revisions.into_iter().map(|t| t.info.revision);
    let Some(newest) = revisions.next() else {
        return Ok(None);
    };
    let (since, emptied) = if holds_files(storage, &newest, old)? {
        (newest, None)
    } else {
        match revisions.next() {
            Some(before) if holds_files(storage, &before, old)? => (before, Some(newest)),
            _ => return Ok(None),
        }
    };
    let ends = (since, emptied);
    if !moves.contains_key(&ends) {
        let to = ends.1.clone().map_or(State::Working, State::At);
        let changes = storage.changes(Some(&ends.0), &to)?;
        moves.insert(ends.clone(), changes);
    }
    let changes = &moves[&ends];
    let pairs: Vec<(&str, &str)> = changes
        .iter()
        .filter(|c| c.kind == ChangeKind::Moved)
        .filter_map(|c| Some((c.from.as_deref()?, c.path.as_str())))
        .collect();
    let Some(new) = moved_folder(old, &pairs) else {
        return Ok(None);
    };
    // The files went into a folder that had files of its own, before the
    // move or committed beside it: they moved into it, and the folder did
    // not move. A file added there, and not only moved from old, is one.
    let joined = changes.iter().any(|c| {
        under(&new, &c.path)
            && match c.kind {
                ChangeKind::Added => true,
                ChangeKind::Moved => !c.from.as_deref().is_some_and(|f| under(old, f)),
                _ => false,
            }
    });
    if joined || holds_files(storage, &ends.0, &new)? {
        return Ok(None);
    }
    Ok(Some((new, ends.1.is_some())))
}

/// Whether any file is under path at a revision.
fn holds_files(storage: &dyn Storage, at: &Revision, path: &str) -> Result<bool, storage::Error> {
    Ok(!storage
        .files(&State::At(at.clone()), &Subtree::new(path))?
        .is_empty())
}

/// Where the folder at old went, read from the moves of files, each from
/// where it was to where it is: the folder each file under old is in now,
/// as far below it as it was below old. `/a/x/f` moved to `/b/x/f` puts
/// `/a` at `/b`. The moves of files that are not under old say nothing.
///
/// Every file that says where the folder is must say the same place, and
/// every file that moved from under old must be under it now, or the folder
/// went to more than one place, and None is the answer. A file renamed as
/// it moved says no place of its own, and only has to be under the one the
/// others say. A folder moved to the top is no folder, and is None too.
pub fn moved_folder(old: &str, moves: &[(&str, &str)]) -> Option<String> {
    let mine: Vec<(&str, &str)> = moves
        .iter()
        .copied()
        .filter(|(from, _)| under(old, from) && from.len() > old.len())
        .collect();
    let mut found: Option<&str> = None;
    for (from, to) in &mine {
        // From the `/` after old: where the file sat below the folder.
        let below = &from[old.trim_end_matches('/').len()..];
        let Some(dir) = to.strip_suffix(below).filter(|d| !d.is_empty()) else {
            continue;
        };
        match found {
            None => found = Some(dir),
            Some(f) if f == dir => {}
            Some(_) => return None,
        }
    }
    let dir = found?;
    mine.iter()
        .all(|(_, to)| under(dir, to))
        .then(|| dir.to_string())
}

#[cfg(test)]
mod tests;
