//! What every layout kept in a git repository shares: the checks against
//! the head revision, which is what a clone has, and the files git sees
//! that no layout reads but each must warn of.
//!
//! A clone has what the head revision has, so whether a pile is committed
//! and whether it is being unmade are read off it ([`site`]). Another
//! repository inside this one, and a `.pile` that is a file, are seen
//! among the files git sees ([`loose`]). A declaration that is on disk and
//! that git ignores is in none of these, so it is looked for on disk, where
//! a layout says its homes may be ([`hidden`]). None of it says where a layout
//! keeps its homes: each layout says that itself, and asks this for what
//! history says of them. What only one git layout needs, such as where git
//! saw a folder move, is that layout's own.
//!
//! It is a crate of its own, beside crates/layout, so that crates/layout
//! knows no layout, and a layout kept anywhere but in a git repository
//! need not have this. Each git layout uses only what is public here and
//! in crates/layout, and never another layout.

use std::path::Path;

use piles::doctor::{Finding, Severity};
use piles::{CONFIG_FILE, Home, INTENT_FILE, PILE_DIR, is_toml, join, shown};
use storage::{Content, File, FileKind, IgnoreRule};

use layout::{Ground, Layout, Site, finding, problem_at, reserved};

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
/// its layout says of it, not_a_pile, when it never was. A home whose
/// config git ignores has one, and its finding, among these already, says
/// so in place of not_a_pile.
pub fn site(
    ground: &Ground,
    home: &Home,
    mut findings: Vec<Finding>,
    not_a_pile: impl FnOnce(&Home) -> Finding,
) -> Result<Site, storage::Error> {
    let config_file = home.file(CONFIG_FILE);
    let committed = ground.head()?.files.contains(&config_file);
    let configured = home.get(CONFIG_FILE).is_some();
    let hidden = (findings.iter()).any(|f| f.code == FILE_IGNORED && f.file == config_file);
    if !configured && (committed || !hidden) {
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

/// The code of a finding about a file git ignores in a home git sees.
pub const FILE_IGNORED: &str = "file-ignored";

/// The rule by which git ignores a file, named as a message names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ignored {
    pub rule: IgnoreRule,
    /// The file the rule is in: a `:/` path, or a path on disk when it is
    /// outside the repository.
    pub file: String,
}

impl Ignored {
    /// The rule as the storage answered it, for the working copy at top.
    pub fn new(rule: IgnoreRule, top: Option<&Path>) -> Ignored {
        let file = match top.and_then(|top| rule.file.strip_prefix(top).ok()) {
            Some(rel) => shown(&format!("/{}", rel.display())),
            None => rule.file.display().to_string(),
        };
        Ignored { rule, file }
    }

    /// The rule and where it is written: `"db/", at :/.gitignore:2`.
    pub fn by(&self) -> String {
        format!(
            "\"{}\", at {}:{}",
            self.rule.text, self.file, self.rule.line
        )
    }
}

/// The command that has git track the home at dir, whatever its rules say.
pub fn track(dir: &str) -> String {
    format!("git add -f {}", shell_word(&shown(dir)))
}

/// A word of a command as a shell needs it typed: bare when nothing in it
/// means anything to a shell, and in single quotes otherwise.
pub fn shell_word(s: &str) -> String {
    let plain = !s.is_empty()
        && s.chars().all(|c| {
            c.is_ascii_alphanumeric()
                || matches!(c, '-' | '_' | '.' | '/' | '@' | ':' | '=' | ',' | '+')
        });
    if plain {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', r"'\''"))
    }
}

/// What [`track`] does.
pub const WHY_TRACK: &str = "has git track the pile's home, which is how pile comes to see it";

/// The declarations of a layout that are on disk and that git ignores.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hidden {
    /// Each file git ignores in a home of the working copy, where git sees
    /// another file.
    pub files: Vec<(String, Ignored)>,
    /// Each home git sees nothing of, with the rule that ignores its config.
    pub homes: Vec<(Home, Ignored)>,
}

impl Hidden {
    /// A problem for each file git ignores in this home. `lasting` is what
    /// the fix says besides the command that tracks it.
    pub fn in_home(&self, home: &Home, lasting: impl Fn(&str) -> String) -> Vec<Finding> {
        (self.files.iter())
            .filter(|(file, _)| home.holds(file))
            .map(|(file, ignored)| {
                let unseen = if *file == home.file(CONFIG_FILE) {
                    "the pile"
                } else {
                    "it"
                };
                problem_at(
                    FILE_IGNORED,
                    file,
                    None,
                    format!(
                        "git ignores this file, by the rule {}, so pile does not see {unseen}, \
                         and a clone would not have it",
                        ignored.by()
                    ),
                    format!("have git track it: {}{}", track(&home.dir), lasting(file)),
                )
            })
            .collect()
    }
}

/// What a home git sees nothing of is reported as.
pub fn home_ignored(ignored: &Ignored) -> String {
    format!(
        "a pile is declared here, and git ignores its home, by the rule {}, so pile does not see \
         the pile, and a clone would not have it",
        ignored.by()
    )
}

/// What is on disk under these folders that this layout would read, were it
/// not that git ignores it: a config, an intent, a `.toml` file or a
/// diagram. A file nothing would read is left out, since losing it loses no
/// declaration, and so is a home with no config, which declares no pile.
///
/// A layout names only folders that are its homes, or that hold nothing
/// else. An ignored directory may hold copies of any project's piles, and
/// only where it looks says that none of those is reported. Git is asked
/// for the rules only when a file is on disk that git does not see.
pub fn hidden(
    ground: &Ground,
    layout: &dyn Layout,
    folders: &[String],
) -> Result<Hidden, storage::Error> {
    let folders: Vec<&str> = folders.iter().map(String::as_str).collect();
    let unseen: Vec<Content> = (ground.storage.on_disk(&folders)?.into_iter())
        .filter(|path| !ground.sees(path))
        .map(|path| Content {
            path,
            kind: FileKind::File,
            // Which home a file is in is read off its path alone.
            bytes: Vec::new(),
        })
        .collect();
    let found = layout.find(
        &unseen,
        &reserved(ground.layouts, layout),
        &ground.working.keys,
    );
    let read = |home: &Home, f: &str| {
        f == home.file(CONFIG_FILE)
            || f == home.file(INTENT_FILE)
            || is_toml(f)
            || home.diagram(f).is_some()
    };
    let asked: Vec<&str> = (found.homes.iter())
        .flat_map(|home| home.files.iter().map(move |c| (home, c.path.as_str())))
        .filter(|(home, f)| read(home, f))
        .map(|(_, f)| f)
        .collect();
    let top = ground.storage.working_copy();
    let rules: Vec<(&str, Ignored)> = (asked.iter().copied())
        .zip(ground.storage.ignored(&asked)?)
        .filter_map(|(f, rule)| Some((f, Ignored::new(rule?, top))))
        .collect();
    let mut hidden = Hidden::default();
    for home in &found.homes {
        let mut ignored = (rules.iter())
            .filter(|(f, _)| home.holds(f))
            .map(|(f, rule)| (f.to_string(), rule.clone()));
        if ground.working.homes.iter().any(|h| h.dir == home.dir) {
            hidden.files.extend(ignored);
        } else {
            let config = home.file(CONFIG_FILE);
            if let Some((_, rule)) = ignored.find(|(f, _)| *f == config) {
                hidden.homes.push((home.clone(), rule));
            }
        }
    }
    Ok(hidden)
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
