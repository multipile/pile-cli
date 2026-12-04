//! The repository a command reads: the storage that answers for it, and
//! where the command was run in it.
//!
//! A command that reads a repository calls [`Repository::open`] with the
//! directory it was run in. It never asks git itself: what the storage can
//! be asked is crates/storage/src/lib.rs. It reads the piles of a state
//! once, with [`Repository::read`], and every stage after that is asked of
//! the [`Reading`] it gives. Where the homes are, which crates/layout finds
//! through the storage, is found when the reading is taken. The piles,
//! which crates/piles builds from the homes, and the rows, which
//! crates/graph reads off both, are each worked out once, when a command
//! first asks for them, and a command that asks for neither never has them
//! worked out. A command that compares two states takes a reading of each.
//!
//! Each way a backend fails becomes a refusal here, with a code of its own,
//! and so does a config that cannot be read, and a path two homes declare. So every command refuses one
//! failure in the same words.

use std::cell::OnceCell;
use std::path::Path;

use graph::Relations;
use piles::{Homes, Structure};
use storage::{Content, Error, State, Storage};

use crate::exit::{Code, Refusal};

/// Every layout a repository may keep its piles in, in the order they are
/// asked: the one place that names them. Every other part of the command
/// line asks the layout a home names ([`layout_of`]), and never which one
/// it is. `init` declares in the first when no layout's switch is given.
pub const LAYOUTS: &[&dyn layout::Layout] = &[&layout::in_tree::InTree, &layout::central::Central];

/// The layout whose words a home, a pile or a row carries: what a command
/// asks for anything a message says of a layout.
pub fn layout_of(words: &piles::Words) -> &'static dyn layout::Layout {
    layout::named(LAYOUTS, words.name).expect("every home is found by a layout of the list")
}

/// A repository, opened for the directory a command was run in.
pub struct Repository {
    storage: Box<dyn Storage>,
    here: String,
}

impl Repository {
    /// The repository that encloses dir.
    pub fn open(dir: &Path) -> Result<Repository, Refusal> {
        let storage = storage::open(dir)?;
        let here = match storage.working_copy() {
            Some(top) => path_in(top, dir),
            None => "/".to_string(),
        };
        Ok(Repository { storage, here })
    }

    /// What every question about the repository is asked of.
    pub fn storage(&self) -> &dyn Storage {
        self.storage.as_ref()
    }

    /// Where the command was run, as a path from the top of the repository:
    /// `/` at the top, `/crates/storage` inside it.
    pub fn here(&self) -> &str {
        &self.here
    }

    /// Where the working copy is on disk: the directory `init` and `set`
    /// write `.pile/` files under.
    pub fn top(&self) -> Result<&Path, Refusal> {
        self.storage.working_copy().ok_or_else(|| {
            Refusal::new(
                Code::Failed,
                "this repository has no working copy on disk to write in",
            )
        })
    }

    /// One reading of the repository at a state: the working copy, where a
    /// pile declared a minute ago counts, or a revision. It asks the
    /// storage for the declaration files once, and finds their homes.
    pub fn read(&self, at: &State) -> Result<Reading, Refusal> {
        let layout::Declarations { files, homes } = layout::read(self.storage(), at, LAYOUTS)?;
        Ok(Reading {
            files,
            homes,
            structure: OnceCell::new(),
            relations: OnceCell::new(),
        })
    }
}

/// The piles of a repository at one state, read once: the declaration
/// files and their homes, and the piles and the rows, worked out from them
/// when a command first asks.
pub struct Reading {
    files: Vec<Content>,
    homes: Homes,
    structure: OnceCell<Result<Structure, piles::Error>>,
    relations: OnceCell<Relations>,
}

impl Reading {
    /// Every declaration file, from the top.
    pub fn files(&self) -> &[Content] {
        &self.files
    }

    /// Where the declaration files are kept: every home, with a config or
    /// without, whether or not every config reads.
    pub fn homes(&self) -> &Homes {
        &self.homes
    }

    /// Every pile the homes declare. It refuses whole when one config
    /// cannot be read, every time it is asked.
    pub fn structure(&self) -> Result<&Structure, Refusal> {
        self.structure
            .get_or_init(|| piles::structure(&self.homes))
            .as_ref()
            .map_err(|e| e.clone().into())
    }

    /// Every row the state declares: its piles, and what their `.toml`
    /// files declare that checks. It refuses as [`Reading::structure`]
    /// does.
    pub fn relations(&self) -> Result<&Relations, Refusal> {
        let s = self.structure()?;
        Ok(self
            .relations
            .get_or_init(|| graph::relations(s, &self.files)))
    }
}

/// Where dir is under top, as a path from the top. Both are resolved first,
/// so a directory reached through a symbolic link is still under the top it
/// leads to. A dir not under top is the top.
pub(crate) fn path_in(top: &Path, dir: &Path) -> String {
    let top = std::fs::canonicalize(top).unwrap_or_else(|_| top.to_path_buf());
    let dir = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    let Ok(rel) = dir.strip_prefix(&top) else {
        return "/".to_string();
    };
    let parts: Vec<String> = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    format!("/{}", parts.join("/"))
}

impl From<piles::Error> for Refusal {
    fn from(e: piles::Error) -> Refusal {
        match e {
            piles::Error::Config { .. } => Refusal::new(Code::UnreadableConfig, e.to_string()),
            piles::Error::DeclaredTwice { .. } => {
                Refusal::new(Code::PathClaimedTwice, e.to_string())
                    .next("pile doctor", "names each home, and how to keep one")
                    .next(
                        "pile guide gitpile-layouts",
                        "says how a pile is declared in the tree and centrally",
                    )
            }
        }
    }
}

impl From<layout::Refused> for Refusal {
    fn from(e: layout::Refused) -> Refusal {
        let code = match e.why {
            layout::Why::Usage => Code::Usage,
            layout::Why::NameRequired => Code::NameRequired,
            layout::Why::NotInLayout => Code::NotInLayout,
            layout::Why::InvalidValue => Code::InvalidValue,
        };
        let mut refusal = Refusal::new(code, e.message);
        for (command, why) in e.next {
            refusal = refusal.next(command, why);
        }
        refusal
    }
}

impl From<Error> for Refusal {
    fn from(e: Error) -> Refusal {
        match e {
            Error::NotARepository => Refusal::new(
                Code::NotARepository,
                "not inside a git repository, and pile reads only a git repository",
            )
            .next("git init", "makes this directory a git repository"),
            Error::NoGit => Refusal::new(
                Code::NoGit,
                "pile reads a repository with git, and there is no git on PATH",
            ),
            Error::UnknownRevision(name) => Refusal::new(
                Code::UnknownRevision,
                format!("{name:?} names no revision in this repository"),
            )
            .next("git log --oneline", "lists the revisions there are"),
            Error::Failed(why) => Refusal::new(Code::StorageFailed, why),
            // A new way to fail that has no code here yet still refuses, as
            // the code that asks to be given one.
            other => Refusal::new(Code::Failed, other.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exit::{FAILURE, USAGE};

    #[test]
    fn each_way_a_backend_fails_has_its_own_code() {
        let cases = [
            (Error::NotARepository, "not-a-repository", FAILURE),
            (Error::NoGit, "no-git", FAILURE),
            (
                Error::UnknownRevision("nope".into()),
                "unknown-revision",
                USAGE,
            ),
            (
                Error::Failed("git log: bad".into()),
                "storage-failed",
                FAILURE,
            ),
        ];
        for (e, code, exit) in cases {
            let r = Refusal::from(e);
            assert_eq!((r.code.as_str(), r.exit()), (code, exit));
        }
    }

    #[test]
    fn outside_a_repository_it_refuses_and_says_how_to_make_one() {
        // Opened alone, so a git hook's GIT_DIR, set while this test runs
        // inside one, does not point it at the hook's repository.
        let dir = tempfile::tempdir().unwrap();
        let Err(e) = storage::git::Git::open_alone(dir.path()) else {
            panic!("a temporary directory is in no repository");
        };
        let r = Refusal::from(e);
        assert_eq!(r.code, Code::NotARepository);
        assert_eq!(
            r.text(),
            "pile: not inside a git repository, and pile reads only a git repository\n  \
             git init  makes this directory a git repository\n"
        );
    }

    /// A repository held in memory, opened at its top.
    fn in_memory(m: storage::memory::Memory) -> Repository {
        Repository {
            storage: Box::new(m),
            here: "/".to_string(),
        }
    }

    #[test]
    fn a_reading_refuses_a_config_alike_every_time_and_still_has_its_homes() {
        let mut m = storage::memory::Memory::new();
        m.write("/.pile/config", "kind = gitpile\nversion = 1\n");
        m.write("/.pile/intent.md", "Why.\n");
        let reading = in_memory(m).read(&State::Working).unwrap();
        let first = reading.structure().unwrap_err();
        assert_eq!(first.code, Code::UnreadableConfig);
        assert_eq!(reading.structure().unwrap_err(), first);
        assert_eq!(reading.relations().unwrap_err(), first);
        // The homes are found whether or not a config reads.
        assert_eq!(reading.homes().homes.len(), 1);
        assert_eq!(reading.files().len(), 2);
    }

    #[test]
    fn a_reading_works_out_the_piles_once() {
        let mut m = storage::memory::Memory::new();
        m.write(
            "/.pile/config",
            "kind = gitpile\nversion = 1\nid = aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n",
        );
        let reading = in_memory(m).read(&State::Working).unwrap();
        let first: *const Structure = reading.structure().unwrap();
        assert!(std::ptr::eq(first, reading.structure().unwrap()));
        assert_eq!(reading.structure().unwrap().ordered().len(), 1);
        let rows: *const Relations = reading.relations().unwrap();
        assert!(std::ptr::eq(rows, reading.relations().unwrap()));
    }

    #[test]
    fn here_is_where_the_command_was_run_from_the_top() {
        let top = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(top.path().join("a/b")).unwrap();
        assert_eq!(path_in(top.path(), top.path()), "/");
        assert_eq!(path_in(top.path(), &top.path().join("a/b")), "/a/b");
        let elsewhere = tempfile::tempdir().unwrap();
        assert_eq!(path_in(top.path(), elsewhere.path()), "/");
    }
}
