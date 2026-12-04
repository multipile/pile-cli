//! What the layout finds for doctor: every home in the working copy, and
//! every home the head revision has that the working copy is unmaking,
//! each with what is wrong with where it is, which of its files nothing
//! reads, and whether a clone would have it.
//!
//! A clone has what the head revision has, so the last of these is a check
//! of history, and differs from layout to layout. The checks of a pile on
//! its own are crates/piles' ([`piles::doctor::examine_pile`]), and none
//! is run here: the command line puts the layout's findings and theirs
//! together into one report.

use std::collections::{BTreeMap, BTreeSet};

use piles::config::{self, KEY_IN_REPO_PATH, KEY_NAME};
use piles::doctor::{Finding, Severity};
use piles::{CONFIG_FILE, Home, Homes, INTENT_FILE, Layout, PILE_DIR, is_toml, shown, under};
use storage::{Change, ChangeKind, Content, File, FileKind, Revision, State, Storage, Subtree};

use crate::gitpile;

/// What the layout finds of a repository's homes, for doctor.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Sites {
    /// Every home doctor reports on, in the order of the paths they cover,
    /// two homes of one path by their folders.
    pub homes: Vec<Site>,
    /// What is wrong among the files git sees that are in no home: another
    /// repository, and a `.pile` that is a file. Each belongs to the pile
    /// whose path holds it, or to none, which only the piles can say.
    pub loose: Vec<Finding>,
    /// What is wrong among the declaration files no home holds: each is
    /// read by nothing. No pile's home holds it, so it is in no pile.
    pub unhomed: Vec<Finding>,
}

/// One home, and what the layout finds of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Site {
    /// The home, with the files it holds. A home being unmade holds none.
    pub home: Home,
    /// The head revision has its config, so a clone would have it.
    pub committed: bool,
    /// It has no config, and the head revision has one: the pile is being
    /// unmade, and the removal is not committed yet.
    pub unmade: bool,
    /// What is wrong with where the home is and with the files it holds,
    /// in the order found, then what its history says of a home with no
    /// config: that it is being unmade, or is not a pile. Doctor reports
    /// them before the checks of the pile on its own.
    pub findings: Vec<Finding>,
}

impl Site {
    /// What the home's history says of a pile whose config reads, which
    /// only the checks of a pile on its own can say: that a clone would
    /// not have it, when its config is not committed.
    pub fn history(&self, config_reads: bool) -> Option<Finding> {
        (config_reads && !self.committed).then(|| {
            finding(
                "not-committed",
                Severity::Note,
                &self.home.file(CONFIG_FILE),
                "the config is not in the last commit, so a clone would not have this pile",
                format!(
                    "commit {} to carry the pile to a clone",
                    shown(&self.home.dir)
                ),
            )
        })
    }
}

/// Reads the head revision and the files git sees, and says what the
/// layout finds of the working copy's homes, as [`crate::read`] found them
/// at [`State::Working`]. It fails only when the storage cannot answer.
pub fn survey(storage: &dyn Storage, working: &Homes) -> Result<Sites, storage::Error> {
    let head = match storage.head()? {
        Some(head) => storage.declarations(&State::At(head))?,
        None => Vec::new(),
    };

    // Each home by its folder, never by the path it covers: two homes may
    // cover one path, and each is a row of its own.
    let mut homes: BTreeMap<String, &Home> =
        working.homes.iter().map(|h| (h.dir.clone(), h)).collect();
    // A pile unmade in the working copy, and not yet in a commit: a home
    // whose config is committed, with no file left of it here. It is the
    // home that is gone, so it is matched by its folder: a pile moved
    // elsewhere keeps its id, and still leaves this home being unmade.
    let unmade: Vec<Home> = crate::homes(&head)
        .homes
        .into_iter()
        .filter(|h| h.get(CONFIG_FILE).is_some() && !homes.contains_key(&h.dir))
        .map(|h| Home {
            files: Vec::new(),
            ..h
        })
        .collect();
    for home in &unmade {
        homes.insert(home.dir.clone(), home);
    }
    let committed: BTreeSet<String> = head.into_iter().map(|c| c.path).collect();
    let seen = storage.files(&State::Working, &Subtree::whole())?;

    // Each path a home with a config covers, with the homes that cover it.
    let mut claims: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for home in &working.homes {
        if let Some(path) = covered(home) {
            claims.entry(path).or_default().push(home.dir.clone());
        }
    }

    // In the order of the paths they cover, as a survey is.
    let mut homes: Vec<&Home> = homes.into_values().collect();
    homes.sort_by(|a, b| a.path.cmp(&b.path).then_with(|| a.dir.cmp(&b.dir)));
    // The moves since each revision a gone path is looked for from, asked
    // of the storage once each, and only for a central path that is gone.
    let mut moves = Moves::default();
    let mut sites = Vec::with_capacity(homes.len());
    for home in homes {
        let nested: Vec<&Content> = working
            .nested
            .iter()
            .filter(|c| home.holds(&c.path))
            .collect();
        let is_committed = committed.contains(&home.file(CONFIG_FILE));
        let mut findings = examine(home, &nested);
        findings.extend(placed(
            storage, home, &claims, &seen, &committed, &mut moves,
        )?);
        findings.extend(unconfigured(home, is_committed));
        sites.push(Site {
            home: home.clone(),
            committed: is_committed,
            unmade: is_committed && home.get(CONFIG_FILE).is_none(),
            findings,
        });
    }
    let homes = sites;
    let unhomed = working
        .unhomed
        .iter()
        .map(|file| {
            finding(
                "unread-file",
                Severity::Note,
                file,
                "pile does not read this file, and refuses nothing for it: it is in the folder \
                 that keeps central piles' homes, and in none of them",
                "nothing, unless nothing uses it: each folder beside it is a central pile's \
                 home, and a file here is no pile's",
            )
        })
        .collect();
    Ok(Sites {
        homes,
        loose: other_repositories(&seen),
        unhomed,
    })
}

/// The path a home with a config covers, when its layout can say: always
/// in the tree, and centrally when its config says a path.
fn covered(home: &Home) -> Option<String> {
    home.get(CONFIG_FILE)?;
    match home.layout {
        Layout::InTree => Some(home.path.clone()),
        Layout::Central => gitpile::covers(home),
    }
}

/// What is wrong with how a home's layout says which pile it declares: a
/// key of its config its layout does not allow, and, centrally, a folder
/// whose name is not a name, and a path that is not one or that has no file
/// under it, which git may have seen moved. In either layout, a path
/// another home declares too. Only a central path that is gone asks the
/// storage anything.
fn placed(
    storage: &dyn Storage,
    home: &Home,
    claims: &BTreeMap<String, Vec<String>>,
    seen: &[File],
    committed: &BTreeSet<String>,
    moves: &mut Moves,
) -> Result<Vec<Finding>, storage::Error> {
    let Some(config) = home.get(CONFIG_FILE) else {
        return Ok(Vec::new());
    };
    let file = home.file(CONFIG_FILE);
    let parsed = (config.kind != FileKind::Symlink)
        .then(|| config::parse(&config.bytes).ok())
        .flatten();
    let guide = "pile guide gitpile-layouts says how a pile moves from one layout to the other";
    let mut findings = Vec::new();

    if let Some(cfg) = &parsed {
        let line = |key| cfg.at.get(key).map(|p| p.line);
        match home.layout {
            Layout::InTree if cfg.in_repo_path.is_some() => findings.push(at_line(
                "key-not-in-layout",
                &file,
                line(KEY_IN_REPO_PATH),
                format!(
                    "{KEY_IN_REPO_PATH} is a key of a central pile's config, and this pile is in \
                     the tree, where its path is the folder its .pile/ is in"
                ),
                format!("remove the {KEY_IN_REPO_PATH} line. {guide}"),
            )),
            Layout::Central if cfg.at.contains_key(KEY_NAME) => findings.push(at_line(
                "key-not-in-layout",
                &file,
                line(KEY_NAME),
                format!(
                    "{KEY_NAME} is a key of an in-tree pile's config, and this pile is central, \
                     where its name is its home's folder, {}",
                    home.name
                ),
                format!(
                    "remove the {KEY_NAME} line. To rename the pile, git mv {} {}",
                    git(&home.dir),
                    git(&gitpile::central_home("<name>", "").dir)
                ),
            )),
            _ => {}
        }
    }

    if home.layout == Layout::Central {
        if let Err(why) = config::check_name(&home.name) {
            findings.push(at_line(
                "invalid-name",
                &file,
                None,
                format!(
                    "the pile's name is its home's folder, and {why}. Every command but doctor \
                     refuses until the folder is renamed"
                ),
                format!(
                    "rename the folder: git mv {} {}",
                    git(&home.dir),
                    git(&gitpile::central_home("<name>", "").dir)
                ),
            ));
        }
        match parsed.as_ref().map(|cfg| cfg.central_path()) {
            Some(Err(why)) => findings.push(at_line(
                "path-invalid",
                &file,
                why.line,
                format!(
                    "the config does not say which path the pile covers: {}. Every command \
                     but doctor refuses until it does",
                    // The finding names the line already, so the reason
                    // is said without it.
                    parsed
                        .as_ref()
                        .and_then(|cfg| cfg.in_repo_path.as_deref())
                        .and_then(|value| config::in_repo_path(value).err())
                        .unwrap_or(why.why)
                ),
                format!(
                    "write the {KEY_IN_REPO_PATH} line as a path from the top of the \
                     repository, without :/, such as {KEY_IN_REPO_PATH} = services/billing"
                ),
            )),
            Some(Ok(path)) if !seen.iter().any(|f| under(&path, &f.path)) => {
                findings.push(match moved_to(storage, &path, home, claims, seen, moves)? {
                    Some(new) => at_line(
                        "path-moved",
                        &file,
                        cfg_line(parsed.as_ref()),
                        format!(
                            "git sees no file under {}, the path its {KEY_IN_REPO_PATH} names: \
                             git saw the folder move to {}, and the pile covers nothing until \
                             its {KEY_IN_REPO_PATH} names it",
                            shown(&path),
                            shown(&new)
                        ),
                        format!(
                            "point it at the folder where it is now: pile set {KEY_IN_REPO_PATH} \
                             {} {}. Or move the pile into the tree, into {}. {guide}",
                            git(&new),
                            piles::typed(&home.name),
                            git(&gitpile::home(&new).dir)
                        ),
                    ),
                    None => at_line(
                        "path-gone",
                        &file,
                        cfg_line(parsed.as_ref()),
                        format!(
                            "git sees no file under {}, the path its {KEY_IN_REPO_PATH} names, so \
                             the pile covers nothing: the folder was moved or removed, or git \
                             ignores it",
                            shown(&path)
                        ),
                        format!(
                            "point it at the folder where it is now, with pile set {KEY_IN_REPO_PATH} \
                             <path> {}, or move the pile into the tree, or remove {}. A folder \
                             moved with mv, and not git mv, is seen moved once git add stages \
                             it. {guide}",
                            piles::typed(&home.name),
                            shown(&home.dir)
                        ),
                    ),
                });
            }
            _ => {}
        }
    }

    if let Some(path) = covered(home) {
        let others: Vec<&String> = claims
            .get(&path)
            .into_iter()
            .flatten()
            .filter(|dir| **dir != home.dir)
            .collect();
        if !others.is_empty() {
            // A home whose config is committed is removed from git too, and
            // one that is not is only on disk, where git rm would refuse it.
            let removals: Vec<String> = others
                .iter()
                .map(|dir| {
                    let rm = if committed.contains(&piles::join(dir, &[CONFIG_FILE])) {
                        "git rm -r"
                    } else {
                        "rm -r"
                    };
                    format!("{rm} {}", git(dir))
                })
                .collect();
            let shown_others: Vec<String> = others.iter().map(|dir| shown(dir)).collect();
            findings.push(at_line(
                "path-claimed-twice",
                &file,
                None,
                format!(
                    "{} is declared by {} too, and a path is one pile's. Every command but \
                     doctor refuses until one declaration is removed",
                    shown(&path),
                    shown_others.join(", ")
                ),
                format!(
                    "keep one declaration. To keep this one, {}. {guide}",
                    removals.join(", then ")
                ),
            ));
        }
    }
    Ok(findings)
}

/// The changes between two ends, as the storage answered them, so that two
/// gone paths that look between the same ends ask once. The first end is a
/// revision, and the second one too, or the working copy for None.
type Moves = BTreeMap<(Revision, Option<Revision>), Vec<Change>>;

/// How many moves of one folder, one after another, are followed before the
/// lookup gives up.
const FOLLOWED: usize = 8;

/// Where git saw the folder at old, a path no file git sees is under any
/// more, move to, whether the move is committed or not, and followed
/// through each move after it to where the files are now. None when git
/// saw no move, when the folder's files went to more than one place or
/// into a folder that had files already, or when where they went is not a
/// path a central pile can cover, or is another pile's path: a fix that
/// names it would fail.
///
/// The storage decides which change is a move: git pairs a deleted file
/// with an added one when they are alike enough. A move is read where it
/// was made, so the edits after it do not hide it: a file much changed in
/// the very change that moved it is a deletion and an addition, and is not
/// counted. A folder moved without git, and not yet added, is deleted
/// files and untracked ones, and is no move either.
fn moved_to(
    storage: &dyn Storage,
    old: &str,
    home: &Home,
    claims: &BTreeMap<String, Vec<String>>,
    seen: &[File],
    moves: &mut Moves,
) -> Result<Option<String>, storage::Error> {
    let mut at = old.to_string();
    for _ in 0..FOLLOWED {
        let Some((new, committed)) = moved_once(storage, &at, moves)? else {
            return Ok(None);
        };
        if seen.iter().any(|f| under(&new, &f.path)) {
            let another = claims
                .get(&new)
                .is_some_and(|dirs| dirs.iter().any(|dir| *dir != home.dir));
            return Ok((config::in_repo_path(git(&new)).is_ok() && !another).then_some(new));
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
/// others say. A folder moved to the top is no folder a pile can cover
/// centrally, and is None too.
pub(crate) fn moved_folder(old: &str, moves: &[(&str, &str)]) -> Option<String> {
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

/// The line of a config's `in-repo-path`, where it has one.
fn cfg_line(cfg: Option<&piles::Config>) -> Option<usize> {
    cfg.and_then(|c| c.at.get(KEY_IN_REPO_PATH)).map(|p| p.line)
}

/// A problem with where a home is, at a line of its config where it has
/// one.
fn at_line(
    code: &'static str,
    file: &str,
    line: Option<usize>,
    message: impl Into<String>,
    fix: impl Into<String>,
) -> Finding {
    Finding {
        line,
        ..finding(code, Severity::Problem, file, message, fix)
    }
}

/// A folder as git spells it in a command: from the top, with no `/`
/// before it.
fn git(dir: &str) -> &str {
    dir.trim_start_matches('/')
}

/// A finding about a whole file, which is what every finding here is.
fn finding(
    code: &'static str,
    severity: Severity,
    file: &str,
    message: impl Into<String>,
    fix: impl Into<String>,
) -> Finding {
    Finding {
        code,
        severity,
        file: file.to_string(),
        line: None,
        column: None,
        message: message.into(),
        fix: fix.into(),
    }
}

/// One home: the configs inside it that declare nothing, and the files it
/// holds that nothing reads.
///
/// A file nothing reads, an `unread-file`, is one no part of pile reads: not
/// the config, the intent, a `.toml` file or a diagram. That is not the rule
/// of [`piles::Structure::unread`], which `pile show` lists and which counts
/// a diagram as unread, since nothing that reads a structure reads one.
/// Both answers are pinned as they are, so neither rule changes on its own.
fn examine(home: &Home, nested: &[&Content]) -> Vec<Finding> {
    let config_file = home.file(CONFIG_FILE);
    let intent_file = home.file(INTENT_FILE);

    let mut findings = Vec::new();
    for c in &home.files {
        if nested.iter().any(|n| n.path == c.path) {
            findings.push(finding(
                "pile-in-pile-directory",
                Severity::Problem,
                &c.path,
                format!(
                    "this config is inside {}, a pile's {}, and declares nothing: a pile is a \
                     directory of the repository",
                    shown(&home.dir),
                    match home.layout {
                        Layout::InTree => "own directory",
                        Layout::Central => "home",
                    }
                ),
                match home.layout {
                    Layout::InTree => {
                        "move the directory out of the .pile/ directory, then run pile init in it"
                    }
                    Layout::Central => {
                        "move the directory out of the pile's home, then run pile init in it"
                    }
                },
            ));
        } else if c.path != config_file
            && c.path != intent_file
            && !is_toml(&c.path)
            && home.diagram(&c.path).is_none()
        {
            let fix = match home.layout {
                Layout::InTree => {
                    "nothing, unless nothing uses it: deleting the .pile/ directory to unmake \
                     the pile would delete it too"
                }
                Layout::Central => {
                    "nothing, unless nothing uses it: deleting the pile's home to unmake the \
                     pile would delete it too"
                }
            };
            findings.push(finding(
                "unread-file",
                Severity::Note,
                &c.path,
                "pile does not read this file, and refuses nothing for it. Another program may \
                 keep it here",
                fix,
            ));
        }
    }
    findings
}

/// What a home with no config is: being unmade when its config is
/// committed, and not a pile when it never was. A home with a config has
/// nothing said of it here.
fn unconfigured(home: &Home, committed: bool) -> Option<Finding> {
    if home.get(CONFIG_FILE).is_some() {
        return None;
    }
    let config_file = home.file(CONFIG_FILE);
    Some(if committed {
        finding(
            "unmade",
            Severity::Note,
            &config_file,
            "the config is in the last commit and gone from the working copy, so this pile is \
             being unmade",
            "commit the removal to finish unmaking it, or restore the config to keep the pile",
        )
    } else if home.layout == Layout::Central {
        finding(
            "not-a-pile",
            Severity::Note,
            &config_file,
            "this pile's home has no config, so nothing declares a pile",
            format!(
                "run pile init --central --set name={} in the directory it is to cover, or \
                 remove {}",
                home.name,
                shown(&home.dir)
            ),
        )
    } else {
        finding(
            "not-a-pile",
            Severity::Note,
            &config_file,
            "this .pile/ directory has no config, so nothing declares the directory a pile",
            "run pile init in the directory to declare it one, or remove the .pile/ directory",
        )
    })
}

/// A repository inside the working copy, and a `.pile` that is a file: both
/// read off the files git can see, since neither is a declaration file.
fn other_repositories(seen: &[File]) -> Vec<Finding> {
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

#[cfg(test)]
mod tests;
