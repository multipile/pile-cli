//! What every home in a repository is, and what is wrong with any of them:
//! the shape of the verdict `pile doctor` gives, and the checks of a pile
//! on its own.
//!
//! Where [`structure`](crate::structure) refuses the whole repository over
//! one config it cannot read, [`examine_pile`] reports it beside every
//! other, because reporting a broken pile is what a verdict is for. Every
//! check here reads only the files a home holds, so it is the same in every
//! layout. What is wrong with where a home is, and whether a clone would
//! have it, is crates/layout's to find. The command line puts the two
//! together: it examines each home with [`examine_pile`], puts the
//! layout's findings around them, [`gather`]s the rows, and [`Survey::add`]s
//! what every later stage finds.
//!
//! Each finding has a severity:
//!
//! - A **problem** stops the structure working: a pile nobody can read, two
//!   piles that cannot be told apart, or a pile that says nothing about why
//!   it exists. Any problem fails the verdict.
//! - A **warning** is something to put right that breaks nothing yet.
//! - A **note** is something to know, and breaks nothing.
//!
//! Each finding names its file, from the top, and its line and column where
//! it has them, and says what fixes it. A config's findings have a line and
//! no column. Only structure is checked: what a pile is, where
//! it sits, and what its config and intent say. Nothing here reads what the
//! files a pile holds say, and nothing here reads a `.toml` file in a
//! `.pile/`: crates/graph reads those, and its findings join the same
//! survey.

use std::collections::BTreeMap;

use storage::{Content, FileKind};

use crate::config::{self, Config};
use crate::home::{self, Home, Layout};
use crate::{CONFIG_FILE, INTENT_FILE, Pile, Position, intent, shown, typed, under};

/// How much a finding weighs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Problem,
    Warning,
    Note,
}

impl Severity {
    pub fn word(self) -> &'static str {
        match self {
            Severity::Problem => "problem",
            Severity::Warning => "warning",
            Severity::Note => "note",
        }
    }
}

/// One thing doctor found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// The stable word that names which finding it is.
    pub code: &'static str,
    pub severity: Severity,
    /// The file it is about, from the top of the repository.
    pub file: String,
    /// The line of the file, counting from one, where there is one.
    pub line: Option<usize>,
    /// The column of that line, counting characters from one, where there
    /// is one. A finding with a column always has a line.
    pub column: Option<usize>,
    /// What is wrong, as a sentence.
    pub message: String,
    /// What fixes it, as a sentence.
    pub fix: String,
}

/// What a home is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Is {
    /// A pile, with a config that reads.
    Pile,
    /// It has a config, and the config cannot be read.
    Refused,
    /// It has no config, so nothing declares it a pile.
    NotAPile,
    /// Its config is at the head revision, and gone from the working copy.
    Unmade,
}

impl Is {
    pub fn word(self) -> &'static str {
        match self {
            Is::Pile => "pile",
            Is::Refused => "config refused",
            Is::NotAPile => "not a pile",
            Is::Unmade => "unmade",
        }
    }
}

/// One home, and what doctor found in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The subtree its home covers, from the top: `/lib`.
    pub path: String,
    /// The home itself, from the top: `/lib/.pile`.
    pub home: String,
    /// How the repository keeps the home.
    pub layout: Layout,
    /// The folders inside the home that it does not hold, as its layout
    /// said ([`Home::excludes`]).
    pub excludes: Vec<String>,
    pub is: Is,
    /// What its config says, when it reads.
    pub config: Option<Config>,
    /// What its intent holds, when it has one that is a file, whether its
    /// config reads or not.
    pub intent: Option<String>,
    /// The headline of its intent. Empty when it has none.
    pub headline: String,
    /// The pile at the head revision has the same config file, so a clone
    /// would arrive with the pile.
    pub committed: bool,
    /// The nearest pile above it, by path.
    pub parent: Option<String>,
    /// Problems first, then warnings, then notes, each in the order found.
    pub findings: Vec<Finding>,
}

impl Row {
    pub fn has(&self, severity: Severity) -> usize {
        self.findings
            .iter()
            .filter(|f| f.severity == severity)
            .count()
    }

    /// Whether the row fails the verdict.
    pub fn ailing(&self) -> bool {
        self.has(Severity::Problem) > 0
    }

    /// The pile the row declares, when its config reads.
    pub fn pile(&self) -> Option<Pile> {
        Some(Pile {
            path: self.path.clone(),
            home: self.home.clone(),
            layout: self.layout,
            excludes: self.excludes.clone(),
            config: self.config.clone()?,
            intent: self.intent.clone(),
        })
    }

    /// Whether a file, from the top, is in the row's home.
    pub fn holds(&self, file: &str) -> bool {
        home::name_in(&self.home, &self.excludes, file).is_some()
    }
}

/// Every home, in path order.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Survey {
    pub rows: Vec<Row>,
    /// What was found in no pile: a `.pile` that is a file, or another
    /// repository, with no pile above it.
    pub in_no_pile: Vec<Finding>,
}

impl Survey {
    /// How many rows are piles, refused ones included.
    pub fn piles(&self) -> usize {
        self.rows
            .iter()
            .filter(|r| matches!(r.is, Is::Pile | Is::Refused))
            .count()
    }

    /// How many rows declare no pile.
    pub fn declaring_none(&self) -> usize {
        self.rows.len() - self.piles()
    }

    /// How many rows have a problem.
    pub fn ailing(&self) -> usize {
        self.rows.iter().filter(|r| r.ailing()).count()
    }

    pub fn count(&self, severity: Severity) -> usize {
        self.rows.iter().map(|r| r.has(severity)).sum::<usize>()
            + self
                .in_no_pile
                .iter()
                .filter(|f| f.severity == severity)
                .count()
    }

    /// Adds findings read elsewhere, each to the row whose home holds its
    /// file, and keeps each row's problems first.
    pub fn add(&mut self, findings: Vec<Finding>) {
        for f in findings {
            let row = self
                .rows
                .iter_mut()
                .filter(|r| r.holds(&f.file))
                .max_by_key(|r| r.home.len());
            match row {
                Some(row) => row.findings.push(f),
                None => self.in_no_pile.push(f),
            }
        }
        for row in &mut self.rows {
            row.findings.sort_by_key(|f| f.severity);
        }
    }

    /// Adds findings about files in a pile's subtree and in no home, such
    /// as another repository inside it, each to the row of the nearest pile
    /// whose config reads and whose path holds its file, and keeps each
    /// row's problems first. A finding no such pile holds is in no pile.
    /// Of two piles of one path, the first takes it.
    pub fn add_in_subtree(&mut self, findings: Vec<Finding>) {
        for f in findings {
            // Reversed, so the first of two equally deep wins.
            let row = self
                .rows
                .iter_mut()
                .filter(|r| r.config.is_some() && under(&r.path, &f.file))
                .rev()
                .max_by_key(|r| r.path.len());
            match row {
                Some(row) => row.findings.push(f),
                None => self.in_no_pile.push(f),
            }
        }
        for row in &mut self.rows {
            row.findings.sort_by_key(|f| f.severity);
        }
    }

    /// Whether the verdict fails: some finding is a problem.
    pub fn failed(&self) -> bool {
        self.count(Severity::Problem) > 0
    }

    pub fn find(&self, path: &str) -> Option<&Row> {
        self.rows.iter().find(|r| r.path == path)
    }

    /// The row of the home at dir, from the top: `/lib/.pile`.
    pub fn by_home(&self, dir: &str) -> Option<&Row> {
        self.rows.iter().find(|r| r.home == dir)
    }
}

/// Where in its file a finding is: nowhere in particular, a line, or a
/// line and a column.
enum At {
    File,
    Line(Option<usize>),
    Position(Position),
}

fn finding(
    code: &'static str,
    severity: Severity,
    file: &str,
    at: At,
    message: impl Into<String>,
    fix: impl Into<String>,
) -> Finding {
    let (line, column) = match at {
        At::File => (None, None),
        At::Line(line) => (line, None),
        At::Position(p) => (Some(p.line), Some(p.column)),
    };
    Finding {
        code,
        severity,
        file: file.to_string(),
        line,
        column,
        message: message.into(),
        fix: fix.into(),
    }
}

/// The survey of these rows, each from [`examine_pile`] and whatever its
/// layout found of it: the nearest pile above each, and an id or a name two
/// of them claim. Each row's findings stay in the order found, the claims
/// last: whoever gathers the rows adds what it finds after, and puts each
/// row's problems first once, when all are in.
pub fn gather(mut rows: Vec<Row>) -> Survey {
    // A pile whose config is refused is still a pile above the ones under it.
    let piles: Vec<String> = rows
        .iter()
        .filter(|r| matches!(r.is, Is::Pile | Is::Refused))
        .map(|r| r.path.clone())
        .collect();
    for row in &mut rows {
        row.parent = piles
            .iter()
            .filter(|p| **p != row.path && under(p, &row.path))
            .max_by_key(|p| p.len())
            .cloned();
    }

    claimed_twice(&mut rows);
    Survey {
        rows,
        in_no_pile: Vec::new(),
    }
}

/// One home on its own, from the files it holds: what it is, what its
/// config and its intent say, and what is wrong with them.
///
/// It knows nothing of where the home is kept or of any revision: a row
/// is not committed here, and a home with no config is not a pile. Which
/// of its files nothing reads, and whether a clone would have it, are its
/// layout's to say.
pub fn examine_pile(home: &Home) -> Row {
    let dir = home.path.as_str();
    let config_file = home.file(CONFIG_FILE);
    let intent_file = home.file(INTENT_FILE);
    let mut row = Row {
        path: home.path.clone(),
        home: home.dir.clone(),
        layout: home.layout,
        excludes: home.excludes.clone(),
        is: Is::NotAPile,
        config: None,
        intent: None,
        headline: String::new(),
        committed: false,
        parent: None,
        findings: Vec::new(),
    };
    let intent = home.get(INTENT_FILE);
    let Some(config) = home.get(CONFIG_FILE) else {
        return row;
    };

    row.is = Is::Refused;
    if config.kind == FileKind::Symlink {
        row.findings.push(finding(
            "config-not-a-file",
            Severity::Problem,
            &config_file,
            At::File,
            "the config is a symbolic link, and a config is a file",
            "replace the link with the file it points to",
        ));
        return row;
    }
    let mut cfg = match config::parse(&config.bytes) {
        Ok(cfg) => cfg,
        Err(why) => {
            row.findings.push(finding(
                "unreadable-config",
                Severity::Problem,
                &config_file,
                At::Line(why.line),
                format!("the config cannot be read: {why}"),
                "correct the line it names. Every command but doctor refuses while it cannot be \
                 read",
            ));
            return row;
        }
    };
    row.is = Is::Pile;

    // A central pile's name is its home's folder, so it always has one. Its
    // layout says what is wrong with the folder's name and with its path.
    if home.layout == Layout::Central {
        cfg.name = home.name.clone();
    } else if cfg.name.is_empty() {
        row.findings.push(finding(
            "no-name",
            Severity::Warning,
            &config_file,
            At::File,
            "the pile has no name, so it is typed and shown by its path",
            format!("pile set name <name> {} gives it one", shown(dir)),
        ));
    }
    row.config = Some(cfg);
    intent_findings(&mut row, &intent_file, intent);
    row.intent = intent
        .filter(|c| c.kind != FileKind::Symlink)
        .map(|c| String::from_utf8_lossy(&c.bytes).into_owned());
    row
}

/// What is wrong with a pile's intent, and its headline.
fn intent_findings(row: &mut Row, file: &str, intent: Option<&Content>) {
    let Some(intent) = intent else {
        row.findings.push(finding(
            "no-intent",
            Severity::Problem,
            file,
            At::File,
            "the pile has no intent, so nothing says why it exists",
            "write it: a headline that says what the pile is for, what belongs in it, and the \
             closing pair. pile guide write-an-intent says how",
        ));
        return;
    };
    if intent.kind == FileKind::Symlink {
        row.findings.push(finding(
            "intent-not-a-file",
            Severity::Problem,
            file,
            At::File,
            "the intent is a symbolic link, and an intent is a file",
            "replace the link with the file it points to",
        ));
        return;
    }
    let Ok(text) = std::str::from_utf8(&intent.bytes) else {
        row.findings.push(finding(
            "intent-not-text",
            Severity::Problem,
            file,
            At::File,
            "the intent is not UTF-8 text",
            "write it again as text",
        ));
        return;
    };
    row.headline = intent::headline(text);
    if text.trim().is_empty() {
        row.findings.push(finding(
            "intent-empty",
            Severity::Problem,
            file,
            At::File,
            "the intent is empty, so nothing says why the pile exists",
            "write a headline that says what the pile is for, then what belongs in it, then the \
             closing pair. pile guide write-an-intent says how",
        ));
    } else if let Some(at) = intent::unclosed_comment(text) {
        row.findings.push(finding(
            "intent-comment-unclosed",
            Severity::Problem,
            file,
            At::Position(at),
            "a comment opens here and is never closed, so it hides everything after it",
            "close it with -->, or remove it",
        ));
    } else if row.headline.is_empty() {
        row.findings.push(finding(
            "intent-unanswered",
            Severity::Problem,
            file,
            At::File,
            "the intent has no headline: it is still the question pile init wrote, or holds no \
             prose",
            "replace the comment with why the pile exists, starting with a headline. pile guide \
             write-an-intent says how",
        ));
    }
    if let Some(at) = intent::heading_at(text) {
        row.findings.push(finding(
            "intent-heading",
            Severity::Warning,
            file,
            At::Position(at),
            "the intent opens with a heading. pile says where the pile is, and a path written \
             here goes stale when the pile moves",
            "remove the heading line, so the intent starts with its headline",
        ));
    }
}

/// An id or a name two or more piles claim is a problem in each of them.
fn claimed_twice(rows: &mut [Row]) {
    // Each claim by the home that makes it, since two homes may declare
    // one path, and by the path it is shown as.
    let mut ids: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    let mut names: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    for r in rows.iter() {
        if let Some(cfg) = &r.config {
            let claim = (r.home.clone(), r.path.clone());
            ids.entry(cfg.id.clone()).or_default().push(claim.clone());
            if !cfg.name.is_empty() {
                names.entry(cfg.name.clone()).or_default().push(claim);
            }
        }
    }
    for row in rows.iter_mut() {
        let Some(cfg) = row.config.clone() else {
            continue;
        };
        let file = crate::join(&row.home, &[CONFIG_FILE]);
        let others = |all: &[(String, String)]| -> Vec<String> {
            all.iter()
                .filter(|(home, _)| *home != row.home)
                .map(|(_, p)| shown(p))
                .collect()
        };
        // The copy is given an id of its own by declaring it again, in the
        // layout it is in.
        let again = match row.layout {
            Layout::InTree => format!(
                "in the copy, remove its config, {}, and run pile init in {}, so it has an id of \
                 its own",
                shown(&file),
                shown(&row.path)
            ),
            Layout::Central => format!(
                "in the copy, remove its config, {}, and run pile init --central --set name={} \
                 in {}, so it has an id of its own",
                shown(&file),
                cfg.name,
                shown(&row.path)
            ),
        };
        let also = others(&ids[&cfg.id]);
        if !also.is_empty() {
            row.findings.push(finding(
                "id-claimed-twice",
                Severity::Problem,
                &file,
                At::File,
                format!(
                    "its id {} is claimed by {} too. Copying a {} copies its config",
                    crate::short(&cfg.id),
                    also.join(", "),
                    match row.layout {
                        Layout::InTree => "subtree",
                        Layout::Central => "pile's home",
                    }
                ),
                again,
            ));
        }
        if !cfg.name.is_empty() {
            let also = others(&names[&cfg.name]);
            if !also.is_empty() {
                row.findings.push(finding(
                    "name-claimed-twice",
                    Severity::Problem,
                    &file,
                    At::File,
                    format!(
                        "{} is claimed by {} too, so the name names neither",
                        typed(&cfg.name),
                        also.join(", ")
                    ),
                    "choose again: pile set name <other> in one of them",
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests;
