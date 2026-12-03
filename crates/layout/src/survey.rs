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

use piles::doctor::{Finding, Severity};
use piles::{CONFIG_FILE, Home, Homes, INTENT_FILE, PILE_DIR, is_toml, shown};
use storage::{Content, FileKind, State, Storage, Subtree};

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

    // In the order of the paths they cover, as a survey is.
    let mut homes: Vec<&Home> = homes.into_values().collect();
    homes.sort_by(|a, b| a.path.cmp(&b.path).then_with(|| a.dir.cmp(&b.dir)));
    let homes = homes
        .into_iter()
        .map(|home| {
            let nested: Vec<&Content> = working
                .nested
                .iter()
                .filter(|c| home.holds(&c.path))
                .collect();
            let committed = committed.contains(&home.file(CONFIG_FILE));
            let mut findings = examine(home, &nested);
            findings.extend(unconfigured(home, committed));
            Site {
                home: home.clone(),
                committed,
                unmade: committed && home.get(CONFIG_FILE).is_none(),
                findings,
            }
        })
        .collect();
    Ok(Sites {
        homes,
        loose: other_repositories(storage)?,
    })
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
                    "this config is inside {}, a pile's own directory, and declares nothing: a \
                     pile is a directory of the repository",
                    shown(&home.dir)
                ),
                "move the directory out of the .pile/ directory, then run pile init in it",
            ));
        } else if c.path != config_file
            && c.path != intent_file
            && !is_toml(&c.path)
            && home.diagram(&c.path).is_none()
        {
            findings.push(finding(
                "unread-file",
                Severity::Note,
                &c.path,
                "pile does not read this file, and refuses nothing for it. Another program may \
                 keep it here",
                "nothing, unless nothing uses it: deleting the .pile/ directory to unmake the \
                 pile would delete it too",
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
fn other_repositories(storage: &dyn Storage) -> Result<Vec<Finding>, storage::Error> {
    let mut loose = Vec::new();
    for f in storage.files(&State::Working, &Subtree::whole())? {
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
    Ok(loose)
}

#[cfg(test)]
mod tests;
