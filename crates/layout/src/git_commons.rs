//! What every layout kept in a git repository shares: the checks against
//! the head revision, which is what a clone has, the files git sees that
//! no layout reads but each must warn of, and git's history of where a
//! folder moved.
//!
//! A clone has what the head revision has, so whether a pile is committed
//! and whether it is being unmade are read off it ([`site`]). Another
//! repository inside this one, and a `.pile` that is a file, are seen
//! among the files git sees ([`loose`]). Where a folder that is gone went
//! is read off git's history of moves ([`folder_now`]). None of it says
//! where a layout keeps its homes: each layout says that itself, and asks
//! this for what history says of them.

use std::collections::BTreeMap;

use piles::doctor::{Finding, Severity};
use piles::{CONFIG_FILE, Home, PILE_DIR, join, shown, under};
use storage::{Change, ChangeKind, File, FileKind, Revision, State, Storage, Subtree};

use crate::{Ground, Layout, Site, finding};

/// The sentence a finding about which layout a pile is in ends with: where
/// moving a pile from one git layout to another is told.
pub const GUIDE: &str =
    "pile guide gitpile-layouts says how a pile moves from one layout to the other";

/// The homes of a layout that doctor reports on: its homes in the working
/// copy, and each home of it whose config the head revision has, with no
/// file left of it in the working copy. That one is the home that is gone,
/// so it is matched by its folder: a pile moved elsewhere keeps its id,
/// and still leaves this home being unmade. A home being unmade holds no
/// files.
pub fn homes(ground: &Ground, layout: &dyn Layout) -> Result<Vec<Home>, storage::Error> {
    let mut homes: Vec<Home> = ground.homes_of(layout).cloned().collect();
    let unmade = (ground.head()?.homes.homes.iter())
        .filter(|h| h.layout.name == layout.name())
        .filter(|h| h.get(CONFIG_FILE).is_some())
        .filter(|h| !ground.working.homes.iter().any(|w| w.dir == h.dir))
        .map(|h| Home {
            files: Vec::new(),
            claims: None,
            ..h.clone()
        });
    homes.extend(unmade);
    Ok(homes)
}

/// A home, with what its layout found of it, and what the head revision
/// says of it: whether a clone would have it, and, for a home with no
/// config, that it is being unmade when its config is committed, or what
/// its layout says of it, not_a_pile, when it never was.
pub fn site(
    ground: &Ground,
    home: &Home,
    mut findings: Vec<Finding>,
    not_a_pile: impl FnOnce(&Home) -> Finding,
) -> Result<Site, storage::Error> {
    let config_file = home.file(CONFIG_FILE);
    let committed = ground.head()?.files.contains(&config_file);
    let configured = home.get(CONFIG_FILE).is_some();
    if !configured {
        findings.push(if committed {
            finding(
                "unmade",
                Severity::Note,
                &config_file,
                "the config is in the last commit and gone from the working copy, so this pile \
                 is being unmade",
                "commit the removal to finish unmaking it, or restore the config to keep the pile",
            )
        } else {
            not_a_pile(home)
        });
    }
    Ok(Site {
        home: home.clone(),
        committed,
        unmade: committed && !configured,
        findings,
        when_read: (!committed).then(|| {
            finding(
                "not-committed",
                Severity::Note,
                &config_file,
                "the config is not in the last commit, so a clone would not have this pile",
                format!("commit {} to carry the pile to a clone", shown(&home.dir)),
            )
        }),
    })
}

/// The command that removes the home at dir: from git too when its config
/// is committed, and from the disk alone when it is not, where git rm would
/// refuse it.
pub fn removal(dir: &str, ground: &Ground) -> Result<String, storage::Error> {
    let rm = if ground.head()?.files.contains(&join(dir, &[CONFIG_FILE])) {
        "git rm -r"
    } else {
        "rm -r"
    };
    Ok(format!("{rm} {}", git(dir)))
}

/// A folder as git spells it in a command: from the top, with no `/`
/// before it.
pub fn git(dir: &str) -> &str {
    dir.trim_start_matches('/')
}

/// A repository inside the working copy, and a `.pile` that is a file: both
/// read off the files git can see, since neither is a declaration file.
pub fn loose(seen: &[File]) -> Vec<Finding> {
    let mut loose = Vec::new();
    for f in seen {
        if f.kind == FileKind::Submodule {
            loose.push(finding(
                "holds-repository",
                Severity::Note,
                &f.path,
                "this is another repository inside this one. pile reads none of it, so a pile it \
                 declares is not this repository's",
                "nothing, unless its piles were meant to be this repository's: then make it a \
                 directory of this repository",
            ));
        } else if f.path.rsplit('/').next() == Some(PILE_DIR) {
            loose.push(finding(
                "pile-directory-is-a-file",
                Severity::Problem,
                &f.path,
                "this .pile is a file, and a pile's .pile is a directory, so it declares nothing",
                "remove it, and run pile init in its directory if that is to be a pile",
            ));
        }
    }
    loose
}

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
/// into a folder that had files already. Whether a layout can name where
/// they went is the layout's to say.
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
