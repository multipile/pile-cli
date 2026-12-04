//! The central layout of a git repository.
//!
//! A home is a folder of `/.pile/piles/`, and the folder's name is the
//! pile's: `/.pile/piles/billing/` is the home of `@billing`. Its config
//! says the path it covers, in its `in-repo-path`, which is the one key of
//! a config this layout reads. `/.pile/piles/` is reserved for it, so no
//! other layout reads anything there, and the root's `.pile/` may hold it
//! without being a pile.
//!
//! A central pile does not move with its folder. When git sees no file
//! under its path any more, git's history says where the folder went, and
//! doctor says how to follow it.

use piles::config::{self, Config, KEY_NAME, Keys};
use piles::doctor::{Finding, Severity};
use piles::{CONFIG_FILE, Home, Homes, PILE_DIR, Pile, Words, join, shown, under};
use storage::{Content, FileKind};

use crate::git_commons::{self, GUIDE, Moves, git};
use crate::{Ground, Key, Layout, Move, Refused, Setting, Sites, Why, finding, problem_at};

/// The key of a central config that says the path its pile covers.
pub const KEY_IN_REPO_PATH: &str = "in-repo-path";

/// Where the central layout keeps its homes, one folder for each pile,
/// named as the pile is: `/.pile/piles/billing`. The folder is reserved:
/// the root's `.pile/` excludes it, and may hold it without being a pile
/// itself.
pub const CENTRAL_DIR: &str = "/.pile/piles";

/// The central layout: a folder of `/.pile/piles/` for each pile.
pub struct Central;

/// What a pile's own checks say of a central home.
pub static WORDS: Words = Words {
    name: "central",
    copied: "pile's home",
    declare: "pile init --central --set name={name}",
};

/// The central home of the pile named name, covering path, with no files
/// yet: `/.pile/piles/billing` for `billing`. Where `pile init --central`
/// writes a pile it declares.
pub fn home(name: &str, path: &str) -> Home {
    Home {
        layout: &WORDS,
        dir: join(CENTRAL_DIR, &[name]),
        path: path.to_string(),
        claims: None,
        name: Some(name.to_string()),
        refused: None,
        excludes: Vec::new(),
        files: Vec::new(),
    }
}

impl Layout for Central {
    fn words(&self) -> &'static Words {
        &WORDS
    }

    fn home(&self) -> &'static str {
        "home"
    }

    fn the_home(&self) -> &'static str {
        "the pile's home"
    }

    fn homes(&self) -> [&'static str; 2] {
        ["central home", "central homes"]
    }

    fn apart(&self) -> Option<&'static str> {
        Some("the directory has no .pile/ of its own")
    }

    fn copies(&self) -> &'static str {
        "copying a subtree or a pile's home copies its config: remove one copy's config, and \
         declare that pile again with pile init"
    }

    fn guide(&self) -> &'static str {
        GUIDE
    }

    fn a_pile(&self) -> &'static str {
        "a central pile"
    }

    fn reserves(&self) -> &'static [&'static str] {
        &[CENTRAL_DIR]
    }

    /// One home for each folder of `/.pile/piles/` that holds a
    /// declaration file, with a config or without. A file directly in
    /// `/.pile/piles/` is in no home, and is unhomed.
    ///
    /// A home covers the path its config's `in-repo-path` says. Where the
    /// config is not there, does not read, or says no path, the home covers
    /// its own folder. Where it reads, and its folder's name is not a name
    /// or its path is none, the home is refused: crates/piles refuses such
    /// a pile, and doctor says why.
    fn find(&self, found: &[Content], _reserved: &[&str], keys: &Keys) -> Homes {
        let mut homes: Vec<Home> = Vec::new();
        let mut configs = Vec::new();
        let mut nested = Vec::new();
        let mut unhomed = Vec::new();
        for c in found {
            if !under(CENTRAL_DIR, &c.path) {
                continue;
            }
            let rest = c
                .path
                .strip_prefix(&format!("{CENTRAL_DIR}/"))
                .unwrap_or("");
            let Some((name, inner)) = rest.split_once('/') else {
                unhomed.push(c.path.clone());
                continue;
            };
            if inner == CONFIG_FILE {
                configs.push(c.path.clone());
            } else if format!("/{inner}").ends_with(&format!("/{PILE_DIR}/{CONFIG_FILE}")) {
                nested.push(c.clone());
            }
            match homes.iter_mut().find(|h| h.name.as_deref() == Some(name)) {
                Some(found) => found.files.push(c.clone()),
                None => {
                    let dir = join(CENTRAL_DIR, &[name]);
                    let mut found = home(name, &dir);
                    found.files.push(c.clone());
                    homes.push(found);
                }
            }
        }
        for home in &mut homes {
            home.claims = path_of(home, keys);
            if let Some(path) = &home.claims {
                home.path = path.clone();
            }
            home.refused = refused(home, keys);
        }
        Homes {
            homes,
            configs,
            nested,
            unhomed,
            ..Homes::default()
        }
    }

    fn survey(&self, ground: &Ground) -> Result<Sites, storage::Error> {
        // The moves since each revision a gone path is looked for from,
        // asked of the storage once each, and only for a path that is gone.
        let mut moves = Moves::default();
        let mut homes = Vec::new();
        for home in git_commons::homes(ground, self)? {
            let findings = placed(ground, &home, &mut moves)?;
            homes.push(git_commons::site(ground, &home, findings, not_a_pile)?);
        }
        let unhomed = (ground.working.unhomed.iter())
            .filter(|file| under(CENTRAL_DIR, file))
            .map(|file| {
                finding(
                    "unread-file",
                    Severity::Note,
                    file,
                    "pile does not read this file, and refuses nothing for it: it is in the \
                     folder that keeps central piles' homes, and in none of them",
                    "nothing, unless nothing uses it: each folder beside it is a central pile's \
                     home, and a file here is no pile's",
                )
            })
            .collect();
        Ok(Sites {
            homes,
            loose: git_commons::loose(&ground.seen),
            unhomed,
        })
    }

    fn removal(&self, dir: &str, ground: &Ground) -> Result<String, storage::Error> {
        git_commons::removal(dir, ground)
    }

    fn flag(&self) -> Option<(&'static str, &'static str)> {
        Some((
            "central",
            "keep its declarations in .pile/piles/<name>/ at the top, not in a .pile/ here",
        ))
    }

    fn keys(&self) -> &'static [Key] {
        &[Key {
            name: KEY_IN_REPO_PATH,
            help: "the path a central pile covers",
            value: "<path>",
        }]
    }

    fn said(&self) -> &'static str {
        ", or in-repo-path in place of name for a pile declared centrally (pile guide \
         gitpile-layouts)"
    }

    /// Its name is its home's folder, and is renamed by moving the folder.
    fn kept(&self, key: &str, home: &Home) -> (String, String) {
        if key != KEY_NAME {
            return (
                format!("this pile is central, where its config has no {key}"),
                GUIDE.to_string(),
            );
        }
        let name = home.name.as_deref().unwrap_or_default();
        (
            format!("this pile is central, where its name is its home's folder, {name}"),
            format!(
                "To rename the pile, git mv {} {}",
                git(&home.dir),
                git(&self::home("<name>", "").dir)
            ),
        )
    }

    fn writes(&self, key: &str) -> Option<String> {
        (key == KEY_IN_REPO_PATH).then(|| {
            format!(
                "{key} is written by pile init --central, as the directory it runs in. cd to the \
                 directory first"
            )
        })
    }

    fn check_new(&self, name: &str) -> Result<(), Refused> {
        if !name.is_empty() {
            return Ok(());
        }
        Err(Refused::new(
            Why::NameRequired,
            "a central pile's name is the name of the folder its declarations are kept in, so \
             pile init --central needs one: --set name=<name>",
        )
        .next(
            "pile init --central --set name=<name>",
            "declares this directory centrally, by the name you choose",
        ))
    }

    /// Its in-repo-path is where it runs, which has to be a path one can
    /// be.
    fn new_home(&self, name: &str, path: &str, _reserved: &[&str]) -> Result<Home, Refused> {
        let rel = path.trim_start_matches('/');
        if let Err(why) = in_repo_path(rel) {
            let why = if rel.is_empty() {
                "the top of the repository has no in-repo-path, so it is declared in the tree: \
                 pile init without --central"
                    .to_string()
            } else {
                format!("{} cannot be declared centrally: {why}", shown(path))
            };
            return Err(Refused::new(Why::Usage, why));
        }
        Ok(home(name, path))
    }

    fn new_config(&self, kind: &str, id: &str, _name: &str, path: &str) -> String {
        render(kind, id, path)
    }

    /// A path from the top, never taken away.
    fn value(&self, key: &str, value: Option<&str>) -> Result<String, Refused> {
        let Some(value) = value else {
            return Err(Refused::new(
                Why::InvalidValue,
                format!("{key} is not taken away: it says which path a central pile covers"),
            ));
        };
        in_repo_path(value).map_err(|e| Refused::new(Why::InvalidValue, e))?;
        Ok(value.trim_end_matches('/').to_string())
    }

    /// Its in-repo-path moves it. Its name is its home's folder, and is
    /// renamed by moving the folder, which the refusal spells out.
    fn set(&self, pile: &Pile, key: &str, value: &str) -> Result<Setting, Refused> {
        if key == KEY_IN_REPO_PATH {
            let to = format!("/{value}");
            let when_gone = format!(
                "git sees no file under {} yet, so pile doctor reports path-gone\n\
                 or path-moved until there is one.",
                shown(&to)
            );
            return Ok(Setting {
                moves: Some(Move { to, when_gone }),
            });
        }
        if key != KEY_NAME {
            return Err(Refused::new(
                Why::NotInLayout,
                format!(
                    "{} is a central pile, and its config has no {key}",
                    pile.handle()
                ),
            )
            .next(
                "pile guide gitpile-layouts",
                "says what each layout keeps where, and how a pile moves between them",
            ));
        }
        let new = if value.is_empty() { "<name>" } else { value };
        Err(Refused::new(
            Why::NotInLayout,
            format!(
                "{} is a central pile, whose name is its home's folder, {}, and is never taken \
                 away. It is renamed by moving the folder",
                pile.handle(),
                shown(&pile.home)
            ),
        )
        .next(
            format!("git mv {} {}", git(&pile.home), git(&home(new, "").dir)),
            "renames the pile: its id, and so every link to it, stays",
        )
        .next(
            "pile guide gitpile-layouts",
            "says what each layout keeps where, and how a pile moves between them",
        ))
    }
}

/// The path a central home's config says it covers, when it has a config
/// that reads and says one.
fn path_of(home: &Home, keys: &Keys) -> Option<String> {
    let config = home.get(CONFIG_FILE)?;
    central_path(&config::parse(&config.bytes, keys).ok()?).ok()
}

/// Why a home whose config reads declares no pile: its folder's name is
/// not a name, or its config says no path it can cover.
fn refused(home: &Home, keys: &Keys) -> Option<config::Refused> {
    let config = home.get(CONFIG_FILE)?;
    let cfg = config::parse(&config.bytes, keys).ok()?;
    if let Err(why) = config::check_name(home.name.as_deref().unwrap_or_default()) {
        return Some(config::Refused {
            line: None,
            why: format!("its home's folder is not a name: {why}"),
        });
    }
    central_path(&cfg).err()
}

/// The path a central pile's config says it covers, from the top:
/// `/services/billing`. Refused, naming the line where there is one,
/// when it names no `in-repo-path`, or one that is not a path
/// ([`in_repo_path`]).
pub fn central_path(cfg: &Config) -> Result<String, config::Refused> {
    let Some(value) = cfg.value(KEY_IN_REPO_PATH) else {
        return Err(config::Refused {
            line: None,
            why: format!(
                "it names no {KEY_IN_REPO_PATH}, so nothing says which path the central pile \
                 covers"
            ),
        });
    };
    let line = cfg.at.get(KEY_IN_REPO_PATH).map(|p| p.line);
    in_repo_path(value).map_err(|why| config::Refused {
        line,
        why: match line {
            Some(n) => format!("line {n}: {why}"),
            None => why,
        },
    })
}

/// The path an `in-repo-path` says, as it is held: `services/billing` is
/// `/services/billing`. It is refused, saying why, when it is empty, begins
/// with `/` or `:/`, climbs with `..`, has an empty or `.` segment, or
/// points into a `.pile/`: a path from the top of the repository, only
/// inside it, and never at a pile's declarations. One `/` at its end is
/// let be.
pub fn in_repo_path(value: &str) -> Result<String, String> {
    let example = "a path from the top of the repository, such as services/billing";
    if value.is_empty() {
        return Err(format!("the in-repo-path is empty, and it is {example}"));
    }
    if value.starts_with('/') || value.starts_with(':') {
        return Err(format!(
            "the in-repo-path {value:?} begins with {}, which it is written without: {example}",
            if value.starts_with(':') { ":/" } else { "/" }
        ));
    }
    let path = value.strip_suffix('/').unwrap_or(value);
    for segment in path.split('/') {
        let why = match segment {
            ".." => "climbs with .., and it names a path inside the repository",
            "" | "." => "has an empty or . segment, and it is written plainly",
            ".pile" => "points into a .pile/, which holds declarations and is never a pile",
            _ => continue,
        };
        return Err(format!("the in-repo-path {value:?} {why}: {example}"));
    }
    Ok(format!("/{path}"))
}

/// A new central pile's config, written whole: two comment lines, then
/// `kind`, `version`, `id` and `in-repo-path`, and no `name`, which is its
/// home's folder. `path` is the path it covers, from the top:
/// `/services/billing` is written `services/billing`.
pub fn render(kind: &str, id: &str, path: &str) -> String {
    let mut b = config::render_kind(kind, id, "");
    b.push_str(&format!(
        "{KEY_IN_REPO_PATH} = {}\n",
        path.trim_start_matches('/')
    ));
    b
}

/// What is wrong with how a central home says which pile it declares: a
/// folder whose name is not a name, and a path that is not one or that has no file under it, which
/// git may have seen moved. Only a path that is gone asks the storage
/// anything.
fn placed(ground: &Ground, home: &Home, moves: &mut Moves) -> Result<Vec<Finding>, storage::Error> {
    let Some(config) = home.get(CONFIG_FILE) else {
        return Ok(Vec::new());
    };
    let name = home.name.as_deref().unwrap_or_default();
    let file = home.file(CONFIG_FILE);
    let parsed = (config.kind != FileKind::Symlink)
        .then(|| config::parse(&config.bytes, &ground.working.keys).ok())
        .flatten();
    let mut findings = Vec::new();

    if let Err(why) = config::check_name(name) {
        findings.push(problem_at(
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
                git(&self::home("<name>", "").dir)
            ),
        ));
    }
    match parsed.as_ref().map(central_path) {
        Some(Err(why)) => findings.push(problem_at(
            "path-invalid",
            &file,
            why.line,
            format!(
                "the config does not say which path the pile covers: {}. Every command but \
                 doctor refuses until it does",
                // The finding names the line already, so the reason is said
                // without it.
                parsed
                    .as_ref()
                    .and_then(|cfg| cfg.value(KEY_IN_REPO_PATH))
                    .and_then(|value| in_repo_path(value).err())
                    .unwrap_or(why.why)
            ),
            format!(
                "write the {KEY_IN_REPO_PATH} line as a path from the top of the repository, \
                 without :/, such as {KEY_IN_REPO_PATH} = services/billing"
            ),
        )),
        Some(Ok(path)) if !ground.seen.iter().any(|f| under(&path, &f.path)) => {
            findings.push(match moved_to(ground, &path, home, moves)? {
                Some(new) => problem_at(
                    "path-moved",
                    &file,
                    cfg_line(parsed.as_ref()),
                    format!(
                        "git sees no file under {}, the path its {KEY_IN_REPO_PATH} names: git \
                         saw the folder move to {}, and the pile covers nothing until its \
                         {KEY_IN_REPO_PATH} names it",
                        shown(&path),
                        shown(&new)
                    ),
                    format!(
                        "point it at the folder where it is now: pile set {KEY_IN_REPO_PATH} {} \
                         {}. Or move the pile into the tree, into {}. {GUIDE}",
                        git(&new),
                        piles::typed(name),
                        // An in-tree home is the folder's .pile/.
                        git(&join(&new, &[PILE_DIR]))
                    ),
                ),
                None => problem_at(
                    "path-gone",
                    &file,
                    cfg_line(parsed.as_ref()),
                    format!(
                        "git sees no file under {}, the path its {KEY_IN_REPO_PATH} names, so the \
                         pile covers nothing: the folder was moved or removed, or git ignores it",
                        shown(&path)
                    ),
                    format!(
                        "point it at the folder where it is now, with pile set {KEY_IN_REPO_PATH} \
                         <path> {}, or move the pile into the tree, or remove {}. A folder moved \
                         with mv, and not git mv, is seen moved once git add stages it. {GUIDE}",
                        piles::typed(name),
                        shown(&home.dir)
                    ),
                ),
            });
        }
        _ => {}
    }
    Ok(findings)
}

/// Where git saw the folder at old move to, followed to where its files
/// are now ([`git_commons::folder_now`]), when a central pile can cover it:
/// not the top, nothing in a `.pile/`, and no other pile's path. A fix that
/// named anywhere else would fail.
fn moved_to(
    ground: &Ground,
    old: &str,
    home: &Home,
    moves: &mut Moves,
) -> Result<Option<String>, storage::Error> {
    let Some(new) = git_commons::folder_now(ground.storage, old, &ground.seen, moves)? else {
        return Ok(None);
    };
    let another = (ground.claims.get(&new)).is_some_and(|dirs| dirs.iter().any(|d| *d != home.dir));
    Ok((in_repo_path(git(&new)).is_ok() && !another).then_some(new))
}

/// The line of a config's `in-repo-path`, where it has one.
fn cfg_line(cfg: Option<&Config>) -> Option<usize> {
    cfg.and_then(|c| c.at.get(KEY_IN_REPO_PATH)).map(|p| p.line)
}

/// What a central home with no config, never committed, is.
fn not_a_pile(home: &Home) -> Finding {
    finding(
        "not-a-pile",
        Severity::Note,
        &home.file(CONFIG_FILE),
        "this pile's home has no config, so nothing declares a pile",
        format!(
            "run pile init --central --set name={} in the directory it is to cover, or remove {}",
            home.name.as_deref().unwrap_or_default(),
            shown(&home.dir)
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "9f8e7d6c5b4a39281706f5e4d3c2b1a0";

    fn keys() -> Keys {
        crate::keys(&[&Central])
    }

    #[test]
    fn a_central_config_reads_with_its_path_and_no_name() {
        let c = config::parse(
            render(config::KIND, ID, "/services/billing").as_bytes(),
            &keys(),
        )
        .unwrap();
        assert_eq!(c.name, "");
        assert_eq!(c.value(KEY_IN_REPO_PATH), Some("services/billing"));
        assert_eq!(c.at.get(KEY_IN_REPO_PATH).map(|p| p.line), Some(6));
        assert_eq!(central_path(&c), Ok("/services/billing".to_string()));
        assert!(!render(config::KIND, ID, "/a").contains("name ="));
        // Any value reads: whether it is a path is the layout's to say.
        let odd = config::parse(
            format!("kind = gitpile\nversion = 1\nid = {ID}\nin-repo-path = /x\n").as_bytes(),
            &keys(),
        )
        .unwrap();
        assert_eq!(odd.value(KEY_IN_REPO_PATH), Some("/x"));
        assert_eq!(central_path(&odd).unwrap_err().line, Some(4));
    }

    #[test]
    fn an_unknown_key_is_refused_naming_the_central_key_too() {
        let body = format!("kind = gitpile\nversion = 1\nid = {ID}\ncolour = red\n");
        let err = config::parse(body.as_bytes(), &keys()).unwrap_err();
        assert_eq!(
            err.why,
            "line 4 names \"colour\", and a config holds only kind, version, id and name, or \
             in-repo-path in place of name for a pile declared centrally (pile guide \
             gitpile-layouts)"
        );
    }

    #[test]
    fn an_in_repo_path_is_a_plain_path_inside_the_repository() {
        assert_eq!(
            in_repo_path("services/billing"),
            Ok("/services/billing".into())
        );
        assert_eq!(in_repo_path("a/"), Ok("/a".into()));
        assert_eq!(in_repo_path("a.pile/b"), Ok("/a.pile/b".into()));
        for (bad, says) in [
            ("", "is empty"),
            ("/a", "begins with /"),
            (":/a", "begins with :/"),
            ("a/../b", "climbs with .."),
            ("..", "climbs with .."),
            ("a//b", "empty or . segment"),
            ("./a", "empty or . segment"),
            ("a/.pile", "points into a .pile/"),
            (".pile/piles/x", "points into a .pile/"),
        ] {
            let why = in_repo_path(bad).unwrap_err();
            assert!(why.contains(says), "{bad:?}: {why}");
        }
    }
}
