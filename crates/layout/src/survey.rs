//! What the layouts find for doctor: every home in the working copy, and
//! every home the head revision has that the working copy is unmaking,
//! each with what is wrong with where it is, which of its files nothing
//! reads, and whether a clone would have it.
//!
//! Each layout says what it finds of its own homes ([`Layout::survey`]),
//! and what is said here is every layout's at once: the files in a home
//! that nothing reads, which every layout's homes hold alike, a key of one
//! layout's config in a config of another, and a path two homes declare,
//! whichever layouts keep them. The checks of a pile on
//! its own are crates/piles' ([`piles::doctor::examine_pile`]), and none
//! is run here: the command line puts the layouts' findings and theirs
//! together into one report.

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};

use piles::doctor::{Finding, Severity};
use piles::{CONFIG_FILE, Home, Homes, INTENT_FILE, config, is_toml, shown};
use storage::{Content, File, FileKind, State, Storage, Subtree};

use crate::{Layout, named};

/// What the layouts find of a repository's homes, for doctor.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Sites {
    /// Every home doctor reports on, in the order of the paths they cover,
    /// two homes of one path by their folders.
    pub homes: Vec<Site>,
    /// What is wrong among the files the storage sees that are in no home:
    /// another repository, a `.pile` that is a file, and a home on disk that
    /// the storage is told to ignore. Each belongs to
    /// the pile whose path holds it, or to none, which only the piles can
    /// say. Two layouts that find the same are heard once.
    pub loose: Vec<Finding>,
    /// What is wrong among the declaration files no home holds: each is
    /// read by nothing. No pile's home holds it, so it is in no pile. A home
    /// that is ignored is here too, where no pile's path holds it.
    pub unhomed: Vec<Finding>,
}

/// One home, and what its layout finds of it.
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
    /// What its history says of it once its config reads, which only the
    /// checks of a pile on its own can say: that a clone would not have
    /// it, when its config is not committed.
    pub when_read: Option<Finding>,
}

impl Site {
    /// What the home's history says of a pile whose config reads.
    pub fn history(&self, config_reads: bool) -> Option<Finding> {
        config_reads.then(|| self.when_read.clone()).flatten()
    }
}

/// What a layout surveys its homes on: the storage, the working copy's
/// homes in every layout, the files the storage sees, which home claims
/// which path, and the head revision, read once and only when a layout
/// asks for it.
pub struct Ground<'a> {
    pub storage: &'a dyn Storage,
    /// Every home of the working copy, in every layout surveyed.
    pub working: &'a Homes,
    /// Every layout surveyed.
    pub layouts: &'a [&'a dyn Layout],
    /// Every file the storage sees in the working copy, sorted by path.
    pub seen: Vec<File>,
    /// Each path a home with a config declares, with the folders of the
    /// homes that declare it, in the order of the working copy's homes.
    pub claims: BTreeMap<String, Vec<String>>,
    head: OnceCell<Head>,
}

/// The head revision's declarations: what a clone would have.
#[derive(Debug, Clone, Default)]
pub struct Head {
    /// Every declaration file it has, from the top.
    pub files: BTreeSet<String>,
    /// Their homes, in every layout surveyed.
    pub homes: Homes,
}

impl Ground<'_> {
    /// The head revision's declarations, asked of the storage the first
    /// time a layout asks. A repository with no commit has none.
    pub fn head(&self) -> Result<&Head, storage::Error> {
        if let Some(head) = self.head.get() {
            return Ok(head);
        }
        let found: Vec<Content> = match self.storage.head()? {
            Some(head) => self.storage.declarations(&State::At(head))?,
            None => Vec::new(),
        };
        let head = Head {
            homes: crate::homes(&found, self.layouts),
            files: found.into_iter().map(|c| c.path).collect(),
        };
        Ok(self.head.get_or_init(|| head))
    }

    /// Whether the storage sees a file, from the top, in the working copy.
    pub fn sees(&self, path: &str) -> bool {
        (self.seen)
            .binary_search_by(|f| f.path.as_str().cmp(path))
            .is_ok()
    }

    /// The working copy's homes this layout keeps.
    pub fn homes_of<'b>(&'b self, layout: &'b dyn Layout) -> impl Iterator<Item = &'b Home> {
        self.working
            .homes
            .iter()
            .filter(move |h| h.layout.name == layout.name())
    }

    /// The layout that keeps a home.
    fn layout_of(&self, home: &Home) -> Option<&dyn Layout> {
        named(self.layouts, home.layout.name)
    }
}

/// Reads the files the storage sees, and the head revision when a layout
/// asks, and says what these layouts find of the working copy's homes, as
/// [`crate::read`] found them at [`State::Working`] in the same layouts. It
/// fails only when the storage cannot answer.
pub fn survey(
    storage: &dyn Storage,
    working: &Homes,
    layouts: &[&dyn Layout],
) -> Result<Sites, storage::Error> {
    let seen = storage.files(&State::Working, &Subtree::whole())?;
    let mut ground = Ground {
        storage,
        working,
        layouts,
        seen,
        claims: BTreeMap::new(),
        head: OnceCell::new(),
    };
    let mut claims: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for home in &working.homes {
        if let Some(path) = &home.claims {
            claims
                .entry(path.clone())
                .or_default()
                .push(home.dir.clone());
        }
    }
    ground.claims = claims;

    let mut all = Sites::default();
    for layout in layouts {
        let found = layout.survey(&ground)?;
        all.homes.extend(found.homes);
        for f in found.loose {
            if !all.loose.contains(&f) {
                all.loose.push(f);
            }
        }
        all.unhomed.extend(found.unhomed);
    }
    // In the order of the paths they cover, as a survey is.
    all.homes
        .sort_by(|a, b| (a.home.path.cmp(&b.home.path)).then_with(|| a.home.dir.cmp(&b.home.dir)));
    for site in &mut all.homes {
        // What is in the home comes first, then a key of another layout,
        // then what its layout says. A home that declares a path has a
        // config, and is never one with no config, whose finding its layout
        // puts last.
        let nested: Vec<&Content> = working
            .nested
            .iter()
            .filter(|c| site.home.holds(&c.path))
            .collect();
        let Some(layout) = ground.layout_of(&site.home) else {
            continue;
        };
        let mut findings = examine(layout, &site.home, &nested);
        findings.extend(not_its_keys(&ground, layout, &site.home));
        findings.append(&mut site.findings);
        findings.extend(claimed_twice(&ground, &site.home)?);
        site.findings = findings;
    }
    Ok(all)
}

/// Each key of a home's config that another layout keeps and its own does
/// not, in the order of their lines: the owning layout names whose key it
/// is, and the home's says what it keeps in its place.
fn not_its_keys(ground: &Ground, layout: &dyn Layout, home: &Home) -> Vec<Finding> {
    let Some(config) = home.get(CONFIG_FILE) else {
        return Vec::new();
    };
    if config.kind == FileKind::Symlink {
        return Vec::new();
    }
    let Ok(cfg) = config::parse(&config.bytes, &ground.working.keys) else {
        return Vec::new();
    };
    let mut lines: Vec<(&str, usize)> = cfg.at.iter().map(|(k, p)| (*k, p.line)).collect();
    lines.sort_by_key(|(_, line)| *line);
    let keeps = |l: &dyn Layout, key: &str| l.keys().iter().any(|k| k.name == key);
    let mut findings = Vec::new();
    for (key, line) in lines {
        if keeps(layout, key) {
            continue;
        }
        let Some(owner) =
            (ground.layouts.iter()).find(|o| o.name() != layout.name() && keeps(**o, key))
        else {
            continue;
        };
        let (is, then) = layout.kept(key, home);
        findings.push(problem_at(
            "key-not-in-layout",
            &home.file(CONFIG_FILE),
            Some(line),
            format!("{key} is a key of {}'s config, and {is}", owner.a_pile()),
            format!("remove the {key} line. {then}"),
        ));
    }
    findings
}

/// A path this home declares, when another home declares it too.
fn claimed_twice(ground: &Ground, home: &Home) -> Result<Option<Finding>, storage::Error> {
    let Some(path) = &home.claims else {
        return Ok(None);
    };
    let others: Vec<&String> = (ground.claims.get(path).into_iter())
        .flatten()
        .filter(|dir| **dir != home.dir)
        .collect();
    if others.is_empty() {
        return Ok(None);
    }
    let mut removals = Vec::new();
    for dir in &others {
        let other = ground.working.homes.iter().find(|h| h.dir == **dir);
        if let Some(layout) = other.and_then(|h| ground.layout_of(h)) {
            removals.push(layout.removal(dir, ground)?);
        }
    }
    let shown_others: Vec<String> = others.iter().map(|dir| shown(dir)).collect();
    Ok(Some(problem_at(
        "path-claimed-twice",
        &home.file(CONFIG_FILE),
        None,
        format!(
            "{} is declared by {} too, and a path is one pile's. Every command but doctor \
             refuses until one declaration is removed",
            shown(path),
            shown_others.join(", ")
        ),
        format!(
            "keep one declaration. To keep this one, {}. {}",
            removals.join(", then "),
            ground
                .layout_of(home)
                .map(|l| l.guide())
                .unwrap_or_default()
        ),
    )))
}

/// A problem with where a home is, at a line of its config where it has
/// one.
pub fn problem_at(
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

/// A finding about a whole file, which is what a layout's findings are.
pub fn finding(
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
/// holds that nothing reads, named in its layout's words.
///
/// A file nothing reads, an `unread-file`, is one no part of pile reads: not
/// the config, the intent, a `.toml` file or a diagram. That is not the rule
/// of [`piles::Structure::unread`], which `pile show` lists and which counts
/// a diagram as unread, since nothing that reads a structure reads one.
/// Both answers are pinned as they are, so neither rule changes on its own.
fn examine(layout: &dyn Layout, home: &Home, nested: &[&Content]) -> Vec<Finding> {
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
                    layout.home()
                ),
                format!(
                    "move the directory out of {}, then run pile init in it",
                    layout.the_home()
                ),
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
                format!(
                    "nothing, unless nothing uses it: deleting {} to unmake the pile would \
                     delete it too",
                    layout.the_home()
                ),
            ));
        }
    }
    findings
}

#[cfg(test)]
mod tests;
