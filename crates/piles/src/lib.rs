//! What a pile is, read from its declarations: its config, its id, name and
//! path, which piles it sits in and holds, and its intent.
//!
//! A pile is declared by the config in its home ([`home`]), the folder that
//! holds its declarations, and by nothing else. crates/layout finds the
//! homes in a repository, and [`structure`] builds the [`Structure`] from
//! the configs they hold. Nothing lists the piles, and nothing records which
//! pile holds which: both are worked out again on every read.
//!
//! A path is in the nearest pile at or above it ([`Structure::owner`]).
//! Every question about piles rests on that one rule: which pile a file is
//! in, which pile holds which, what a pile's own files are, and where a
//! change landed ([`changes`]).
//!
//! Nothing here writes, and nothing here reads a repository: it is handed
//! the homes and their files. It takes only the plain types of the storage
//! interface, such as a file's content and a change, and asks it nothing.
//! The command line writes `.pile/` files with what [`config`] and
//! [`intent`] render.

use std::collections::BTreeMap;
use std::fmt;
use std::ops::Deref;

use storage::{Content, FileKind, Subtree};

pub mod changes;
pub mod config;
pub mod doctor;
pub mod home;
pub mod intent;
pub mod measure;

pub use config::Config;
pub use home::{Home, Homes, Layout};

/// The path of the pile at the top of a repository.
pub const ROOT: &str = "/";
/// The name of the folder a layout keeps piles' declarations in. The
/// in-tree layout puts one in the folder a pile covers, as its home:
/// `/lib/.pile` for `/lib`.
pub const PILE_DIR: &str = ".pile";
/// The file in a home that declares its pile.
pub const CONFIG_FILE: &str = "config";
/// The file in a home that says why its pile exists.
pub const INTENT_FILE: &str = "intent.md";
/// How a name is typed when it must be read as a name: `@lib`.
pub const SIGIL: &str = "@";
/// What a declaration file's name ends in when it holds tables of nodes,
/// types and values. crates/graph reads each one, so none is an unread file.
pub const TOML: &str = ".toml";

/// Whether a declaration file holds tables, which crates/graph reads:
/// `/lib/.pile/types.toml`.
pub fn is_toml(path: &str) -> bool {
    path.ends_with(TOML)
}

/// The folder in a home that holds its diagrams.
pub const DIAGRAMS_DIR: &str = "diagrams";
/// What a diagram's file name ends in.
pub const DIAGRAM: &str = ".diagram";

/// Where something is written in a file: its line and its column, each
/// counting from one. A column counts characters, not bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

/// What stops the piles being read from their homes. That the storage
/// could not hand the homes over is crates/layout's error, which holds
/// this one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// A pile's config could not be read. `file` is where it is, from the
    /// top of the repository, and `why` says which line is wrong and how.
    Config { file: String, why: config::Refused },
    /// Two homes declare a pile of one path: an in-tree one and a central
    /// one, or two central ones. `homes` are their folders, from the top,
    /// in the order of their configs. Read as either, the other pile's
    /// paths would go to it without a word.
    DeclaredTwice { path: String, homes: Vec<String> },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Config { file, why } => write!(f, "{}: {why}", shown(file)),
            Error::DeclaredTwice { path, homes } => {
                let homes: Vec<String> = homes.iter().map(|h| shown(h)).collect();
                write!(
                    f,
                    "{} is declared twice, by {}, and a path is one pile's",
                    shown(path),
                    homes.join(" and ")
                )
            }
        }
    }
}

impl std::error::Error for Error {}

/// One pile: the subtree it covers, its home, what its config says, and
/// its intent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pile {
    pub path: String,
    /// The folder that holds its declarations, from the top: `/lib/.pile`.
    pub home: String,
    /// How the repository keeps its home.
    pub layout: Layout,
    /// The folders inside its home that the home does not hold, as its
    /// layout said ([`Home::excludes`]).
    pub excludes: Vec<String>,
    pub config: Config,
    /// What the intent in its home holds. None when it has none.
    pub intent: Option<String>,
}

impl Deref for Pile {
    type Target = Config;
    fn deref(&self) -> &Config {
        &self.config
    }
}

impl Pile {
    /// The first eight characters of the id, which is how a report prints it.
    pub fn short_id(&self) -> &str {
        short(&self.id)
    }

    /// The pile as every report heads it: the name with its `@` where it has
    /// one, then the path, then the short id.
    pub fn heading(&self) -> String {
        heading(&self.name, &self.path, self.short_id())
    }

    /// What to type to name the pile: `@` and its name where it has one, and
    /// its path, written from the top, where it does not.
    pub fn handle(&self) -> String {
        if self.name.is_empty() {
            shown(&self.path)
        } else {
            typed(&self.name)
        }
    }

    /// The headline of its intent. Empty when it has no intent, or one with no
    /// prose yet.
    pub fn headline(&self) -> String {
        self.intent
            .as_deref()
            .map(intent::headline)
            .unwrap_or_default()
    }

    /// Where its config is, from the top of the repository.
    pub fn config_path(&self) -> String {
        join(&self.home, &[CONFIG_FILE])
    }

    /// Where its intent is, from the top of the repository.
    pub fn intent_path(&self) -> String {
        join(&self.home, &[INTENT_FILE])
    }

    /// A file's name in its home, when its home holds the file:
    /// `/lib/.pile/links.toml` is `links.toml` for `/lib`.
    pub fn in_home<'a>(&self, file: &'a str) -> Option<&'a str> {
        home::name_in(&self.home, &self.excludes, file)
    }
}

/// The first eight characters of an id.
pub fn short(id: &str) -> &str {
    id.get(..8).unwrap_or(id)
}

/// A name as it is typed: `@lib`.
pub fn typed(name: &str) -> String {
    format!("{SIGIL}{name}")
}

/// A pile as a report heads it: `@lib  /packages/lib  9f8e7d6c`, or
/// `/packages/lib  9f8e7d6c` for a pile with no name.
pub fn heading(name: &str, path: &str, id: &str) -> String {
    let path = shown(path);
    if name.is_empty() {
        format!("{path}  {id}")
    } else {
        format!("{}  {path}  {id}", typed(name))
    }
}

/// How a path from the top of the repository is written when it is shown or
/// typed: `:/` and the path, so `:/packages/lib`, and `:/` for the top. The
/// form says the path is from the top, wherever it is read or pasted.
/// Inside this crate a path is held as `/packages/lib`.
pub fn shown(path: &str) -> String {
    format!(":{path}")
}

/// The form in which a path from the top is typed: `:/`.
pub const FROM_TOP: &str = ":/";

/// A path under a pile's path: `join("/a", &[".pile", "config"])` is
/// `/a/.pile/config`, and the root gives `/.pile/config`.
pub fn join(base: &str, rest: &[&str]) -> String {
    let mut out = base.trim_end_matches('/').to_string();
    for part in rest {
        out.push('/');
        out.push_str(part);
    }
    out
}

/// Whether path is under the pile at prefix: the same path, or one that
/// continues it past a `/`. So `/packages/lib` does not hold
/// `/packages/library`.
pub fn under(prefix: &str, path: &str) -> bool {
    if prefix == ROOT {
        return true;
    }
    path == prefix
        || path
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// How many segments down a path is. The root is at none.
fn depth(p: &str) -> usize {
    if p == ROOT { 0 } else { p.matches('/').count() }
}

/// Every pile in a repository, and the declaration files nothing here reads.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Structure {
    /// Deepest first, and by path among equals. So the first pile that holds
    /// a path is the nearest one above it.
    piles: Vec<Pile>,
    /// Every file in a home that is not a pile's config, its intent or a
    /// `.toml` file, such as `notes.md`, sorted. Each is skipped,
    /// and nothing is refused for it.
    ///
    /// This is what `pile show` lists as a pile's unread files. It is not
    /// the rule of doctor's `unread-file` finding, which crates/layout's
    /// survey applies to each home: that one leaves out a home's diagrams,
    /// which crates/diagrams reads from the homes, and this one counts them,
    /// since nothing that reads a structure reads a diagram. Both answers
    /// are pinned as they are, so neither rule changes on its own.
    pub unread: Vec<String>,
}

impl Structure {
    /// A structure of these piles, held deepest first.
    pub fn new(mut piles: Vec<Pile>, mut unread: Vec<String>) -> Structure {
        piles.sort_by(|a, b| {
            depth(&b.path)
                .cmp(&depth(&a.path))
                .then_with(|| a.path.cmp(&b.path))
        });
        unread.sort();
        Structure { piles, unread }
    }

    pub fn is_empty(&self) -> bool {
        self.piles.is_empty()
    }

    pub fn len(&self) -> usize {
        self.piles.len()
    }

    /// The piles in path order, which is how a person reads them. A pile
    /// comes before the piles under it, though not always right before them:
    /// `/lib-v2` sorts between `/lib` and `/lib/sub`.
    pub fn ordered(&self) -> Vec<&Pile> {
        let mut out: Vec<&Pile> = self.piles.iter().collect();
        out.sort_by(|a, b| a.path.cmp(&b.path));
        out
    }

    /// The pile at a path.
    pub fn find(&self, path: &str) -> Option<&Pile> {
        self.piles.iter().find(|p| p.path == path)
    }

    /// The pile a path is in: the nearest pile at or above it.
    pub fn owner(&self, path: &str) -> Option<&Pile> {
        self.piles.iter().find(|p| under(&p.path, path))
    }

    /// The pile a pile sits in: the nearest pile strictly above it.
    pub fn parent(&self, path: &str) -> Option<&Pile> {
        self.piles
            .iter()
            .find(|p| p.path != path && under(&p.path, path))
    }

    /// Where a pile is mounted: the pile it is mounted in, which in a git
    /// repository is its parent, and its path relative to that pile, with no
    /// leading `/`: `/lib/sub` is mounted in `/lib` at `sub`. None for a top
    /// of the mount tree, which is mounted in no pile.
    pub fn mount(&self, path: &str) -> Option<(&Pile, String)> {
        let parent = self.parent(path)?;
        let rest = if parent.path == ROOT {
            path
        } else {
            &path[parent.path.len()..]
        };
        Some((parent, rest.trim_start_matches('/').to_string()))
    }

    /// The tops of the mount tree, in path order: the piles mounted in no
    /// pile. The root pile alone when there is one, and otherwise each pile
    /// with no pile above it.
    pub fn tops(&self) -> Vec<&Pile> {
        self.ordered()
            .into_iter()
            .filter(|p| self.parent(&p.path).is_none())
            .collect()
    }

    /// The piles a pile holds directly, in path order. A pile inside one of
    /// them is that one's.
    pub fn children(&self, path: &str) -> Vec<&Pile> {
        let mut out: Vec<&Pile> = self
            .piles
            .iter()
            .filter(|q| q.path != path && under(path, &q.path))
            .filter(|q| self.parent(&q.path).is_some_and(|p| p.path == path))
            .collect();
        out.sort_by(|a, b| a.path.cmp(&b.path));
        out
    }

    /// The pile at a path and every pile under it, in path order.
    pub fn from(&self, prefix: &str) -> Vec<&Pile> {
        let mut out: Vec<&Pile> = self
            .piles
            .iter()
            .filter(|p| under(prefix, &p.path))
            .collect();
        out.sort_by(|a, b| a.path.cmp(&b.path));
        out
    }

    /// A pile's own files, as a subtree: its directory, less every pile it
    /// holds.
    pub fn own(&self, path: &str) -> Subtree {
        self.children(path)
            .into_iter()
            .fold(Subtree::new(path), |s, c| s.except(&c.path))
    }

    /// What a pile's history is read from: its own files and its
    /// declarations. A central pile's home is outside its directory, so it
    /// is added, and each central home under a pile's directory is another
    /// pile's, so it is taken away: a change to `/.pile/piles/billing/`
    /// is billing's, and not the root's.
    pub fn history_of(&self, pile: &Pile) -> Subtree {
        let mut s = self.own(&pile.path);
        if !under(&pile.path, &pile.home) {
            s = s.and(&pile.home);
        }
        for other in &self.piles {
            if other.home != pile.home
                && !under(&other.path, &other.home)
                && under(&pile.path, &other.home)
            {
                s = s.except(&other.home);
            }
        }
        s
    }

    /// The piles that claim a name, in path order.
    pub fn by_name(&self, name: &str) -> Vec<&Pile> {
        self.ordered()
            .into_iter()
            .filter(|p| !p.name.is_empty() && p.name == name)
            .collect()
    }

    /// Every name a pile claims, sorted, each once.
    pub fn names(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .piles
            .iter()
            .filter(|p| !p.name.is_empty())
            .map(|p| p.name.clone())
            .collect();
        out.sort();
        out.dedup();
        out
    }

    /// Each id two or more piles claim, with the piles that claim it, in path
    /// order.
    pub fn duplicate_ids(&self) -> BTreeMap<String, Vec<&Pile>> {
        claimed_twice(self.ordered(), |p| Some(p.id.as_str()))
    }

    /// Each name two or more piles claim, with the piles that claim it, in
    /// path order.
    pub fn duplicate_names(&self) -> BTreeMap<String, Vec<&Pile>> {
        claimed_twice(self.ordered(), |p| {
            (!p.name.is_empty()).then_some(p.name.as_str())
        })
    }

    /// The declaration files nothing reads that are in a pile's home, from
    /// the top: `/lib/.pile/notes.md`.
    pub fn unread_in(&self, pile: &Pile) -> Vec<String> {
        self.unread
            .iter()
            .filter(|f| pile.in_home(f).is_some())
            .cloned()
            .collect()
    }

    /// The pile a change to a path is a change to: the pile whose home
    /// holds it, for one of a pile's declarations, and otherwise the pile
    /// it is in. They differ only for a central pile's declarations, which
    /// are in the root's directory and are the central pile's.
    pub fn changed(&self, path: &str) -> Option<&Pile> {
        self.home_of(path).or_else(|| self.owner(path))
    }

    /// The pile whose home holds a declaration file, from the top:
    /// `/lib/.pile/links.toml` is `/lib`'s. None for a file in no pile's
    /// home, such as one in a `.pile/` with no config.
    pub fn home_of(&self, file: &str) -> Option<&Pile> {
        self.piles
            .iter()
            .filter(|p| p.in_home(file).is_some())
            .max_by_key(|p| p.home.len())
    }
}

fn claimed_twice(
    piles: Vec<&Pile>,
    key: impl Fn(&Pile) -> Option<&str>,
) -> BTreeMap<String, Vec<&Pile>> {
    let mut by: BTreeMap<String, Vec<&Pile>> = BTreeMap::new();
    for p in piles {
        if let Some(k) = key(p) {
            by.entry(k.to_string()).or_default().push(p);
        }
    }
    by.retain(|_, v| v.len() >= 2);
    by
}

/// The piles these homes declare: one for each home with a config.
///
/// It fails whole when one config cannot be read, and names the first
/// such config in the order the layout found the configs
/// ([`Homes::configs`]). Read as no config, that pile's paths would go to
/// the pile above it without a word.
pub fn structure(homes: &Homes) -> Result<Structure, Error> {
    // A config that cannot be read refuses the rest, and the first such
    // config in the order the files were found is the one named.
    let order: BTreeMap<&str, usize> = homes
        .configs
        .iter()
        .enumerate()
        .map(|(i, c)| (c.as_str(), i))
        .collect();
    let mut configs: Vec<(&Home, &Content)> = homes
        .homes
        .iter()
        .filter_map(|h| Some((h, h.get(CONFIG_FILE)?)))
        .collect();
    configs.sort_by_key(|(_, c)| order.get(c.path.as_str()));

    let mut piles = Vec::new();
    for (home, c) in configs {
        let file = c.path.clone();
        if c.kind == FileKind::Symlink {
            return Err(Error::Config {
                file,
                why: config::Refused {
                    line: None,
                    why: "it is a symbolic link, and a config is a file".to_string(),
                },
            });
        }
        let mut config = config::parse(&c.bytes).map_err(|why| Error::Config {
            file: file.clone(),
            why,
        })?;
        if home.layout == Layout::Central {
            // Its name is its folder's, and its path what its config says:
            // a pile with neither read would be a pile of no path.
            config::check_name(&home.name).map_err(|why| Error::Config {
                file: file.clone(),
                why: config::Refused {
                    line: None,
                    why: format!("its home's folder is not a name: {why}"),
                },
            })?;
            config
                .central_path()
                .map_err(|why| Error::Config { file, why })?;
            config.name = home.name.clone();
        }
        piles.push(Pile {
            path: home.path.clone(),
            home: home.dir.clone(),
            layout: home.layout,
            excludes: home.excludes.clone(),
            config,
            intent: intent_in(home).map(|c| String::from_utf8_lossy(&c.bytes).into_owned()),
        });
    }

    // A path is one pile's. Two homes that declare one, in either layout,
    // are refused whole, naming the first such path.
    let mut by_path: BTreeMap<&str, Vec<&Pile>> = BTreeMap::new();
    for p in &piles {
        by_path.entry(p.path.as_str()).or_default().push(p);
    }
    if let Some((path, twice)) = by_path.into_iter().find(|(_, v)| v.len() > 1) {
        return Err(Error::DeclaredTwice {
            path: path.to_string(),
            homes: twice.iter().map(|p| p.home.clone()).collect(),
        });
    }

    // Every other file in a home is read by nothing, but a `.toml` file,
    // which crates/graph reads. So is an intent in a home that declares no
    // pile.
    let mut unread = Vec::new();
    for home in &homes.homes {
        let config = home.get(CONFIG_FILE);
        let intent = config.and(intent_in(home));
        for c in &home.files {
            let read = [config, intent]
                .into_iter()
                .flatten()
                .any(|r| r.path == c.path);
            if !read && !is_toml(&c.path) {
                unread.push(c.path.clone());
            }
        }
    }
    Ok(Structure::new(piles, unread))
}

/// A home's intent, when it holds one that is a file.
fn intent_in(home: &Home) -> Option<&Content> {
    home.get(INTENT_FILE)
        .filter(|c| c.kind != FileKind::Symlink)
}

#[cfg(test)]
mod tests;
