//! The in-tree layout of a git repository.
//!
//! A home is a `.pile/` folder, and it covers the folder it is in, so
//! `/lib/.pile/` is the home of `/lib`. The first `.pile` in a file's path
//! decides which home holds it, so a `.pile/` inside another is part of the
//! outer one's home. Its config says the pile's name. A folder another
//! layout reserves is none of its homes, and none of their files.
//!
//! A `.pile/` git ignores is looked for only in a directory git sees files
//! in. There it is this repository's own. An ignored directory may hold
//! copies of any project's piles, and none of those is reported.
//!
//! It implements crates/layout's trait, and asks crates/layout-git-commons
//! what history says of its homes. It uses no other layout.

use std::collections::BTreeSet;

use piles::config::{self, KEY_NAME, Keys};
use piles::doctor::{Finding, Severity};
use piles::{CONFIG_FILE, Home, Homes, PILE_DIR, Pile, ROOT, Words, join, under};
use storage::{Content, File};

use layout::{Ground, Key, Layout, Refused, Setting, Sites, Why, finding};
use layout_git_commons::{self as git_commons, GUIDE};

/// The in-tree layout: a `.pile/` in each folder a pile covers.
pub struct InTree;

/// What a pile's own checks say of an in-tree home.
pub static WORDS: Words = Words {
    name: "in-tree",
    copied: "subtree",
    declare: "pile init",
};

/// The in-tree home of the folder at path, with no files yet:
/// `/lib/.pile` for `/lib`, and `/.pile` for the top. It does not hold the
/// folders inside it that another layout reserves: the top's does not hold
/// a folder of `/.pile/` that a layout read beside it keeps its homes in.
pub fn home(path: &str, reserved: &[&str]) -> Home {
    let dir = join(path, &[PILE_DIR]);
    Home {
        layout: &WORDS,
        excludes: (reserved.iter())
            .filter(|r| under(&dir, r))
            .map(|r| r.to_string())
            .collect(),
        dir,
        path: path.to_string(),
        claims: None,
        name: None,
        refused: None,
        files: Vec::new(),
    }
}

impl Layout for InTree {
    fn words(&self) -> &'static Words {
        &WORDS
    }

    fn home(&self) -> &'static str {
        "own directory"
    }

    fn the_home(&self) -> &'static str {
        "the .pile/ directory"
    }

    fn homes(&self) -> [&'static str; 2] {
        [".pile/ directory", ".pile/ directories"]
    }

    fn copies(&self) -> &'static str {
        "copying a subtree copies its config: remove one copy's .pile/config, and run pile init \
         there"
    }

    fn guide(&self) -> &'static str {
        GUIDE
    }

    fn a_pile(&self) -> &'static str {
        "an in-tree pile"
    }

    /// One home for each `.pile/` folder that holds a declaration file,
    /// with a config or without. A file in no `.pile/` is in no home. A
    /// home with a config declares the folder its `.pile/` is in, always.
    fn find(&self, found: &[Content], reserved: &[&str], _keys: &Keys) -> Homes {
        let mut homes: Vec<Home> = Vec::new();
        let mut configs = Vec::new();
        let mut nested = Vec::new();
        for c in found {
            if reserved.iter().any(|r| under(r, &c.path)) {
                continue;
            }
            let Some((path, rest)) = split(&c.path) else {
                continue;
            };
            if rest == CONFIG_FILE {
                configs.push(c.path.clone());
            } else if rest.ends_with(&format!("/{PILE_DIR}/{CONFIG_FILE}")) {
                nested.push(c.clone());
            }
            match homes.iter_mut().find(|h| h.path == path) {
                Some(found) => found.files.push(c.clone()),
                None => {
                    let mut found = home(&path, reserved);
                    found.files.push(c.clone());
                    homes.push(found);
                }
            }
        }
        homes.sort_by(|a, b| a.path.cmp(&b.path));
        for home in &mut homes {
            home.claims = home.get(CONFIG_FILE).map(|_| home.path.clone());
        }
        Homes {
            homes,
            configs,
            nested,
            ..Homes::default()
        }
    }

    fn survey(&self, ground: &Ground) -> Result<Sites, storage::Error> {
        let hidden = git_commons::hidden(ground, self, &may_be_homes(&ground.seen))?;
        let mut homes = Vec::new();
        for home in git_commons::homes(ground, self)? {
            let ignored = hidden.in_home(&home, |_| String::new());
            homes.push(git_commons::site(ground, &home, ignored, not_a_pile)?);
        }
        let mut loose = git_commons::loose(&ground.seen);
        loose.extend(hidden.homes.iter().map(|(home, ignored)| {
            finding(
                "home-ignored",
                Severity::Warning,
                &home.file(CONFIG_FILE),
                git_commons::home_ignored(ignored),
                format!(
                    "have git track it: {}. Or remove it, if it is no pile of this repository",
                    git_commons::track(&home.dir)
                ),
            )
        }));
        Ok(Sites {
            homes,
            loose,
            unhomed: Vec::new(),
        })
    }

    fn removal(&self, dir: &str, ground: &Ground) -> Result<String, storage::Error> {
        git_commons::removal(dir, ground)
    }

    fn keys(&self) -> &'static [Key] {
        &[Key {
            name: KEY_NAME,
            help: "the name of a pile declared in the tree",
            value: "<name>",
        }]
    }

    /// Its path is the folder its `.pile/` is in, which no key says.
    fn kept(&self, _key: &str, _home: &Home) -> (String, String) {
        (
            "this pile is in the tree, where its path is the folder its .pile/ is in".to_string(),
            GUIDE.to_string(),
        )
    }

    /// Its home is the folder's `.pile/`, wherever the folder is.
    fn new_home(&self, _name: &str, path: &str, reserved: &[&str]) -> Result<Home, Refused> {
        Ok(home(path, reserved))
    }

    fn new_config(&self, kind: &str, id: &str, name: &str, _path: &str) -> String {
        config::render_kind(kind, id, name)
    }

    /// A name, or none after `--forget`.
    fn value(&self, _key: &str, value: Option<&str>) -> Result<String, Refused> {
        let Some(value) = value else {
            return Ok(String::new());
        };
        config::check_name(value).map_err(|e| Refused::new(Why::InvalidValue, e))?;
        Ok(value.to_string())
    }

    /// Its name is set, and moves nothing. Any other key is another
    /// layout's.
    fn set(&self, pile: &Pile, key: &str, _value: &str) -> Result<Setting, Refused> {
        if key == KEY_NAME {
            return Ok(Setting::default());
        }
        Err(Refused::new(
            Why::NotInLayout,
            format!(
                "{} is declared in the tree, so it has no {key}: its path is the folder its \
                 .pile/ is in",
                pile.handle()
            ),
        )
        .next(
            "pile guide gitpile-layouts",
            "says what each layout keeps where, and how a pile moves between them",
        ))
    }
}

/// The `.pile/` of each directory that holds a file git sees, and the top's:
/// every folder that is an in-tree home, or would be if git did not ignore
/// it. Most are not there.
fn may_be_homes(seen: &[File]) -> Vec<String> {
    let mut dirs: BTreeSet<&str> = BTreeSet::from([""]);
    for f in seen {
        let mut path = f.path.as_str();
        // Up to a directory already found, whose own are found too.
        while let Some((dir, _)) = path.rsplit_once('/') {
            if !dirs.insert(dir) {
                break;
            }
            path = dir;
        }
    }
    (dirs.into_iter())
        .filter(|dir| !dir.split('/').any(|part| part == PILE_DIR))
        .map(|dir| join(dir, &[PILE_DIR]))
        .collect()
}

/// What a `.pile/` with no config, never committed, is.
fn not_a_pile(home: &Home) -> Finding {
    finding(
        "not-a-pile",
        Severity::Note,
        &home.file(CONFIG_FILE),
        "this .pile/ directory has no config, so nothing declares the directory a pile",
        "run pile init in the directory to declare it one, or remove the .pile/ directory",
    )
}

/// The folder whose `.pile/` holds a declaration file, and what is after
/// it: `/a/.pile/b/c` is in `/a`, as `b/c`. The first `.pile` decides, so a
/// `.pile/` inside another belongs to the outer one.
fn split(path: &str) -> Option<(String, String)> {
    let at = path.find(&format!("/{PILE_DIR}/"))?;
    let dir = if at == 0 {
        ROOT.to_string()
    } else {
        path[..at].to_string()
    };
    Some((dir, path[at + PILE_DIR.len() + 2..].to_string()))
}

#[cfg(test)]
mod tests;
