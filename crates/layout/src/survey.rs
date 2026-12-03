//! doctor's survey of a repository: every home in the working copy, and
//! every pile the head revision has that the working copy is unmaking.
//!
//! Each home is examined with the checks of a pile on its own
//! ([`piles::doctor::examine_pile`]). What is added here is what only the
//! layout can see: where a home is, which of its files nothing reads, and
//! whether a clone would have it. A clone has what the head revision has,
//! so the last of these is a check of history, and differs from layout to
//! layout.

use std::collections::{BTreeMap, BTreeSet};

use piles::doctor::{self, Finding, Is, Row, Severity, Survey};
use piles::{CONFIG_FILE, Home, INTENT_FILE, PILE_DIR, is_toml, shown, under};
use storage::{Content, FileKind, State, Storage, Subtree};

/// Reads the head revision and the files git sees, and says what every home
/// among these declaration files, read from the working copy, is, and what
/// is wrong with any of them. It fails only when the storage cannot answer.
pub fn survey(storage: &dyn Storage, found: &[Content]) -> Result<Survey, storage::Error> {
    let head = match storage.head()? {
        Some(head) => storage.declarations(&State::At(head))?,
        None => Vec::new(),
    };

    // Each home by its folder, never by the path it covers: two homes may
    // cover one path, and each is a row of its own.
    let found = crate::homes(found);
    let mut homes: BTreeMap<String, &Home> =
        found.homes.iter().map(|h| (h.dir.clone(), h)).collect();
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
    let rows: Vec<Row> = homes
        .into_iter()
        .map(|home| {
            let nested: Vec<&Content> = found
                .nested
                .iter()
                .filter(|c| home.holds(&c.path))
                .collect();
            examine(home, &nested, &committed)
        })
        .collect();

    let mut survey = doctor::gather(rows);
    survey.in_no_pile = other_repositories(storage, &mut survey.rows)?;
    // Problems first, once every finding is in.
    for row in &mut survey.rows {
        row.findings.sort_by_key(|f| f.severity);
    }
    Ok(survey)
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

/// One home: the configs inside it that declare nothing, the files it holds
/// that nothing reads, the checks of a pile on its own, and whether the
/// head revision has its config.
///
/// A file nothing reads, an `unread-file`, is one no part of pile reads: not
/// the config, the intent, a `.toml` file or a diagram. That is not the rule
/// of [`piles::Structure::unread`], which `pile show` lists and which counts
/// a diagram as unread, since nothing that reads a structure reads one.
/// Both answers are pinned as they are, so neither rule changes on its own.
fn examine(home: &Home, nested: &[&Content], committed: &BTreeSet<String>) -> Row {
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

    let mut row = doctor::examine_pile(home);
    findings.append(&mut row.findings);
    row.findings = findings;
    row.committed = committed.contains(&config_file);
    match row.is {
        Is::NotAPile if row.committed => {
            row.is = Is::Unmade;
            row.findings.push(finding(
                "unmade",
                Severity::Note,
                &config_file,
                "the config is in the last commit and gone from the working copy, so this pile \
                 is being unmade",
                "commit the removal to finish unmaking it, or restore the config to keep the pile",
            ));
        }
        Is::NotAPile => row.findings.push(finding(
            "not-a-pile",
            Severity::Note,
            &config_file,
            "this .pile/ directory has no config, so nothing declares the directory a pile",
            "run pile init in the directory to declare it one, or remove the .pile/ directory",
        )),
        Is::Pile if !row.committed => row.findings.push(finding(
            "not-committed",
            Severity::Note,
            &config_file,
            "the config is not in the last commit, so a clone would not have this pile",
            format!("commit {} to carry the pile to a clone", shown(&home.dir)),
        )),
        _ => {}
    }
    row
}

/// A repository inside the working copy, and a `.pile` that is a file: both
/// read off the files git can see, since neither is a declaration file.
fn other_repositories(
    storage: &dyn Storage,
    rows: &mut [Row],
) -> Result<Vec<Finding>, storage::Error> {
    let mut loose = Vec::new();
    let files = storage.files(&State::Working, &Subtree::whole())?;
    let piles: BTreeSet<String> = rows
        .iter()
        .filter(|r| r.config.is_some())
        .map(|r| r.path.clone())
        .collect();
    let owner = |path: &str| -> Option<String> {
        piles
            .iter()
            .filter(|p| under(p, path))
            .max_by_key(|p| p.len())
            .cloned()
    };
    for f in files {
        let finding = if f.kind == FileKind::Submodule {
            finding(
                "holds-repository",
                Severity::Note,
                &f.path,
                "this is another repository inside this one. pile reads none of it, so a pile it \
                 declares is not this repository's",
                "nothing, unless its piles were meant to be this repository's: then make it a \
                 directory of this repository",
            )
        } else if f.path.rsplit('/').next() == Some(PILE_DIR) {
            finding(
                "pile-directory-is-a-file",
                Severity::Problem,
                &f.path,
                "this .pile is a file, and a pile's .pile is a directory, so it declares nothing",
                "remove it, and run pile init in its directory if that is to be a pile",
            )
        } else {
            continue;
        };
        match owner(&f.path).and_then(|pile| rows.iter_mut().find(|r| r.path == pile)) {
            Some(row) => row.findings.push(finding),
            None => loose.push(finding),
        }
    }
    Ok(loose)
}

#[cfg(test)]
mod tests;
