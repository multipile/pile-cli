//! What puts every layout together, read with layouts made up for the
//! tests from repositories held in memory. No real layout is read here:
//! each is a crate of its own, which tests what it finds of its homes, and
//! crates/layout-central tests how the git layouts are read together.

use piles::config::{self, KEY_NAME};
use piles::doctor::{Finding, Severity};
use piles::{CONFIG_FILE, Pile, join, under};
use storage::memory::Memory;
use storage::{Content, FileKind, State, Storage};

use super::*;

/// A layout made up for the tests: a folder of `top` for each pile, whose
/// config says the path it covers in `key`. Its homes are kept in a
/// `.pile/`, as a storage finds declaration files only there.
pub(crate) struct Kept {
    words: &'static Words,
    /// The folder it keeps its homes in, which it reserves.
    top: &'static [&'static str],
    /// The key of its config that says the path a home covers.
    key: &'static str,
    keys: &'static [Key],
    said: &'static str,
    a_pile: &'static str,
    /// A pile of it is named by its config, and not by its home's folder.
    name_in_config: bool,
}

static LEFT_WORDS: Words = Words {
    name: "left",
    copied: "left home",
    declare: "pile init --left --set name={name}",
};

static RIGHT_WORDS: Words = Words {
    name: "right",
    copied: "right home",
    declare: "pile init --right",
};

/// Its homes are folders of `/.pile/left`, named as their piles are, and
/// a config says the path in `left-path`.
pub(crate) static LEFT: Kept = Kept {
    words: &LEFT_WORDS,
    top: &["/.pile/left"],
    key: "left-path",
    keys: &[Key {
        name: "left-path",
        help: "the path a left pile covers",
        value: "<path>",
    }],
    said: ", or left-path in place of name for a left pile",
    a_pile: "a left pile",
    name_in_config: false,
};

/// Its homes are folders of `/.pile/right`, a config says the pile's name,
/// a key every config reads that the left layout does not keep, and the
/// path in `right-path`.
pub(crate) static RIGHT: Kept = Kept {
    words: &RIGHT_WORDS,
    top: &["/.pile/right"],
    key: "right-path",
    keys: &[
        Key {
            name: KEY_NAME,
            help: "the name of a right pile",
            value: "<name>",
        },
        Key {
            name: "right-path",
            help: "the path a right pile covers",
            value: "<path>",
        },
    ],
    said: ", or right-path for a right pile",
    a_pile: "a right pile",
    name_in_config: true,
};

/// The made-up layouts, in the order they are asked.
pub(crate) const LAYOUTS: &[&dyn Layout] = &[&LEFT, &RIGHT];

impl Kept {
    /// The home of the pile named name, covering path, with no files yet.
    fn at(&self, name: &str, path: &str) -> Home {
        Home {
            layout: self.words,
            dir: join(self.top[0], &[name]),
            path: path.to_string(),
            claims: None,
            name: (!self.name_in_config).then(|| name.to_string()),
            refused: None,
            excludes: Vec::new(),
            files: Vec::new(),
        }
    }

    /// A config of it, for the pile named name, covering path.
    pub(crate) fn config(&self, id: &str, name: &str, path: &str) -> String {
        self.new_config(config::KIND, id, name, path)
    }
}

impl Layout for Kept {
    fn words(&self) -> &'static Words {
        self.words
    }

    fn home(&self) -> &'static str {
        "home"
    }

    fn the_home(&self) -> &'static str {
        "the home"
    }

    fn homes(&self) -> [&'static str; 2] {
        ["home", "homes"]
    }

    fn copies(&self) -> &'static str {
        "remove one copy's config"
    }

    fn guide(&self) -> &'static str {
        "the guide says how a pile moves between layouts"
    }

    fn a_pile(&self) -> &'static str {
        self.a_pile
    }

    fn reserves(&self) -> &'static [&'static str] {
        self.top
    }

    /// One home for each folder of its top that holds a declaration file.
    /// A file directly in the top is in no home, and a config deeper in a
    /// home declares nothing.
    fn find(&self, found: &[Content], _reserved: &[&str], keys: &Keys) -> Homes {
        let mut homes: Vec<Home> = Vec::new();
        let (mut configs, mut nested, mut unhomed) = (Vec::new(), Vec::new(), Vec::new());
        for c in found {
            let Some(rest) = (c.path.strip_prefix(self.top[0])).and_then(|r| r.strip_prefix('/'))
            else {
                continue;
            };
            let Some((name, inner)) = rest.split_once('/') else {
                unhomed.push(c.path.clone());
                continue;
            };
            if inner == CONFIG_FILE {
                configs.push(c.path.clone());
            } else if inner.ends_with(&format!("/{CONFIG_FILE}")) {
                nested.push(c.clone());
            }
            let dir = join(self.top[0], &[name]);
            match homes.iter_mut().find(|h| h.dir == dir) {
                Some(home) => home.files.push(c.clone()),
                None => {
                    let mut home = self.at(name, &dir);
                    home.files.push(c.clone());
                    homes.push(home);
                }
            }
        }
        for home in &mut homes {
            home.claims = (home.get(CONFIG_FILE))
                .and_then(|c| config::parse(&c.bytes, keys).ok())
                .and_then(|cfg| cfg.value(self.key).map(|v| format!("/{v}")));
            if let Some(path) = &home.claims {
                home.path = path.clone();
            }
        }
        Homes {
            homes,
            configs,
            nested,
            unhomed,
            ..Homes::default()
        }
    }

    /// Each of its homes, all committed. A file named `stray` anywhere is
    /// loose, as every layout finds it alike, and a file directly in its
    /// top is read by nothing.
    fn survey(&self, ground: &Ground) -> Result<Sites, storage::Error> {
        let homes = (ground.homes_of(self))
            .map(|home| Site {
                home: home.clone(),
                committed: true,
                unmade: false,
                findings: Vec::new(),
                when_read: None,
            })
            .collect();
        let loose = (ground.seen.iter())
            .filter(|f| f.path.ends_with("/stray"))
            .map(|f| {
                finding(
                    "stray",
                    Severity::Note,
                    &f.path,
                    "a stray file",
                    "remove it",
                )
            })
            .collect();
        let unhomed = (ground.working.unhomed.iter())
            .filter(|file| under(self.top[0], file))
            .map(|file| finding("unread-file", Severity::Note, file, "in no home", "nothing"))
            .collect();
        Ok(Sites {
            homes,
            loose,
            unhomed,
        })
    }

    fn removal(&self, dir: &str, _ground: &Ground) -> Result<String, storage::Error> {
        Ok(format!("rm -r {}", dir.trim_start_matches('/')))
    }

    fn keys(&self) -> &'static [Key] {
        self.keys
    }

    fn said(&self) -> &'static str {
        self.said
    }

    fn kept(&self, key: &str, _home: &Home) -> (String, String) {
        (
            format!(
                "this pile is {}, where its config has no {key}",
                self.name()
            ),
            self.guide().to_string(),
        )
    }

    fn new_home(&self, name: &str, path: &str, _reserved: &[&str]) -> Result<Home, Refused> {
        Ok(self.at(name, path))
    }

    fn new_config(&self, kind: &str, id: &str, name: &str, path: &str) -> String {
        let mut b = config::render_kind(kind, id, if self.name_in_config { name } else { "" });
        b.push_str(&format!(
            "{} = {}\n",
            self.key,
            path.trim_start_matches('/')
        ));
        b
    }

    fn value(&self, _key: &str, value: Option<&str>) -> Result<String, Refused> {
        Ok(value.unwrap_or_default().to_string())
    }

    fn set(&self, _pile: &Pile, _key: &str, _value: &str) -> Result<Setting, Refused> {
        Ok(Setting::default())
    }
}

static WHOLE_WORDS: Words = Words {
    name: "whole",
    copied: "top home",
    declare: "pile init --whole",
};

/// A layout made up for the tests that reserves nothing: one home, the
/// top's `/.pile`, covering the whole repository, whose config says the
/// pile's name. It holds every declaration file under it but those in the
/// folders other layouts reserve, which its home excludes.
struct Whole;

impl Layout for Whole {
    fn words(&self) -> &'static Words {
        &WHOLE_WORDS
    }

    fn home(&self) -> &'static str {
        "home"
    }

    fn the_home(&self) -> &'static str {
        "the top's home"
    }

    fn homes(&self) -> [&'static str; 2] {
        ["home", "homes"]
    }

    fn copies(&self) -> &'static str {
        "remove one copy's config"
    }

    fn guide(&self) -> &'static str {
        "the guide says how a pile moves between layouts"
    }

    fn a_pile(&self) -> &'static str {
        "a whole pile"
    }

    fn find(&self, found: &[Content], reserved: &[&str], _keys: &Keys) -> Homes {
        let mut home = Home {
            layout: &WHOLE_WORDS,
            dir: "/.pile".to_string(),
            path: "/".to_string(),
            claims: None,
            name: None,
            refused: None,
            excludes: (reserved.iter())
                .filter(|r| under("/.pile", r))
                .map(|r| r.to_string())
                .collect(),
            files: Vec::new(),
        };
        let mut configs = Vec::new();
        for c in found {
            if !under("/.pile", &c.path) || reserved.iter().any(|r| under(r, &c.path)) {
                continue;
            }
            if c.path == home.file(CONFIG_FILE) {
                configs.push(c.path.clone());
                home.claims = Some(home.path.clone());
            }
            home.files.push(c.clone());
        }
        Homes {
            homes: if home.files.is_empty() {
                Vec::new()
            } else {
                vec![home]
            },
            configs,
            ..Homes::default()
        }
    }

    fn survey(&self, ground: &Ground) -> Result<Sites, storage::Error> {
        let homes = (ground.homes_of(self))
            .map(|home| Site {
                home: home.clone(),
                committed: true,
                unmade: false,
                findings: Vec::new(),
                when_read: None,
            })
            .collect();
        Ok(Sites {
            homes,
            ..Sites::default()
        })
    }

    fn removal(&self, dir: &str, _ground: &Ground) -> Result<String, storage::Error> {
        Ok(format!("rm -r {}", dir.trim_start_matches('/')))
    }

    fn keys(&self) -> &'static [Key] {
        &[]
    }

    fn kept(&self, key: &str, _home: &Home) -> (String, String) {
        (
            format!("this pile is whole, where its config has no {key}"),
            self.guide().to_string(),
        )
    }

    fn new_home(&self, _name: &str, _path: &str, _reserved: &[&str]) -> Result<Home, Refused> {
        Err(Refused::new(
            Why::Usage,
            "the whole layout has its one home",
        ))
    }

    fn new_config(&self, kind: &str, id: &str, name: &str, _path: &str) -> String {
        config::render_kind(kind, id, name)
    }

    fn value(&self, _key: &str, value: Option<&str>) -> Result<String, Refused> {
        Ok(value.unwrap_or_default().to_string())
    }

    fn set(&self, _pile: &Pile, _key: &str, _value: &str) -> Result<Setting, Refused> {
        Ok(Setting::default())
    }
}

const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const C: &str = "cccccccccccccccccccccccccccccccc";

/// A declaration file holding text.
fn file(path: &str, text: &str) -> Content {
    Content {
        path: path.to_string(),
        kind: FileKind::File,
        bytes: text.as_bytes().to_vec(),
    }
}

#[test]
fn the_keys_of_every_layout_are_read_and_the_refusal_of_another_says_each() {
    let k = keys(LAYOUTS);
    // name is one of the four every config reads.
    assert_eq!(k.more, ["left-path", "right-path"]);
    assert_eq!(
        k.said,
        ", or left-path in place of name for a left pile, or right-path for a right pile"
    );
    // A key two layouts keep is read once.
    assert_eq!(keys(&[&LEFT, &LEFT]).more, ["left-path"]);
    assert_eq!(keys(&[]), Keys::default());
    let err = config::parse(
        format!("kind = gitpile\nversion = 1\nid = {A}\ncolour = red\n").as_bytes(),
        &k,
    )
    .unwrap_err();
    assert!(err.why.ends_with(&k.said), "{}", err.why);
}

#[test]
fn each_layout_is_told_the_folders_the_others_keep_and_is_found_by_its_name() {
    assert_eq!(reserved(LAYOUTS, &LEFT), ["/.pile/right"]);
    assert_eq!(reserved(LAYOUTS, &RIGHT), ["/.pile/left"]);
    assert!(reserved(&[&LEFT], &LEFT).is_empty());
    assert_eq!(named(LAYOUTS, "right").map(|l| l.name()), Some("right"));
    assert_eq!(LEFT.name(), LEFT_WORDS.name);
    assert!(named(LAYOUTS, "in-tree").is_none());
}

#[test]
fn the_homes_of_every_layout_are_put_together_in_the_order_of_their_paths() {
    let found = [
        file("/.pile/right/b/config", &RIGHT.config(B, "b", "/x")),
        file("/.pile/left/a/intent.md", "Why.\n"),
        file("/.pile/left/a/config", &LEFT.config(A, "", "/x/y")),
        file("/.pile/left/z/config", &LEFT.config(C, "", "/a")),
        file("/.pile/right/c/config", &RIGHT.config(C, "c", "/a")),
        file("/.pile/left/z/inner/config", ""),
        file("/.pile/left/loose.md", ""),
        file("/.pile/right/note.md", ""),
        file("/elsewhere/.pile/config", ""),
    ];
    let homes = homes(&found, LAYOUTS);
    let at: Vec<(&str, &str, &str)> = (homes.homes.iter())
        .map(|h| (h.path.as_str(), h.dir.as_str(), h.layout.name))
        .collect();
    // Two homes of one path, by their folders.
    assert_eq!(
        at,
        [
            ("/a", "/.pile/left/z", "left"),
            ("/a", "/.pile/right/c", "right"),
            ("/x", "/.pile/right/b", "right"),
            ("/x/y", "/.pile/left/a", "left"),
        ]
    );
    // The configs in the order they were found, whichever layout keeps
    // them, so the first that cannot be read is the one named.
    assert_eq!(
        homes.configs,
        [
            "/.pile/right/b/config",
            "/.pile/left/a/config",
            "/.pile/left/z/config",
            "/.pile/right/c/config",
        ]
    );
    // What each layout says of the files in none of its homes, in the
    // order of the layouts.
    let nested: Vec<&str> = homes.nested.iter().map(|c| c.path.as_str()).collect();
    assert_eq!(nested, ["/.pile/left/z/inner/config"]);
    assert_eq!(
        homes.unhomed,
        ["/.pile/left/loose.md", "/.pile/right/note.md"]
    );
    // Every config is read with the keys of every layout: a left config
    // read alone would refuse right-path.
    assert_eq!(homes.keys, keys(LAYOUTS));
    let alone = super::homes(&found, &[&RIGHT]);
    assert_eq!(alone.homes.len(), 2);
    assert_eq!(alone.keys.more, ["right-path"]);
}

#[test]
fn a_state_is_read_once_and_its_piles_are_those_its_homes_declare() {
    let mut m = Memory::new();
    m.write("/.pile/left/lib/config", LEFT.config(A, "", "/lib"));
    m.write("/.pile/left/lib/intent.md", "The parser.\n");
    m.write("/.pile/right/b/config", RIGHT.config(B, "app", "/app"));
    let r = m.commit("declare");
    m.remove("/.pile/left/lib/config");

    let then = read(&m, &State::At(r), LAYOUTS).unwrap();
    assert_eq!(then.files.len(), 3);
    assert_eq!(then.homes, homes(&then.files, LAYOUTS));
    let s = piles::structure(&then.homes).unwrap();
    assert_eq!(locate(&then.files, LAYOUTS).unwrap().structure, s);
    let lib = s.find("/lib").unwrap();
    // A left pile is named by its home's folder, a right one by its config.
    assert_eq!((lib.name.as_str(), lib.id.as_str()), ("lib", A));
    assert_eq!(*lib.layout, LEFT_WORDS);
    assert_eq!(lib.headline(), "The parser.");
    let app = s.find("/app").unwrap();
    assert_eq!(
        (app.name.as_str(), app.home.as_str()),
        ("app", "/.pile/right/b")
    );
    assert_eq!(*app.layout, RIGHT_WORDS);

    // The working copy's home has no config, and declares nothing.
    let now = locate(&read(&m, &State::Working, LAYOUTS).unwrap().files, LAYOUTS).unwrap();
    assert!(now.structure.find("/lib").is_none());
    assert!(now.homes.homes.iter().any(|h| h.dir == "/.pile/left/lib"));
}

#[test]
fn a_config_that_cannot_be_read_refuses_every_pile_and_so_does_a_path_declared_twice() {
    let broken = |path: &str| file(path, "kind = gitpile\n");
    let err = locate(
        &[
            broken("/.pile/right/b/config"),
            broken("/.pile/left/a/config"),
        ],
        LAYOUTS,
    )
    .unwrap_err();
    assert!(
        err.to_string().starts_with(":/.pile/right/b/config"),
        "{err}"
    );

    let twice = [
        file("/.pile/right/b/config", &RIGHT.config(B, "b", "/x")),
        file("/.pile/left/a/config", &LEFT.config(A, "", "/x")),
    ];
    assert_eq!(
        locate(&twice, LAYOUTS).unwrap_err(),
        piles::Error::DeclaredTwice {
            path: "/x".into(),
            // In the order their configs were found.
            homes: vec!["/.pile/right/b".into(), "/.pile/left/a".into()],
        }
    );
}

#[test]
fn a_home_that_holds_a_folder_another_layout_reserves_holds_none_of_its_files() {
    let mut m = Memory::new();
    m.write(
        "/.pile/config",
        Whole.new_config(config::KIND, A, "top", "/"),
    );
    m.write("/.pile/intent.md", "The whole of it.\n");
    m.write("/.pile/notes.md", "");
    m.write("/.pile/left/lib/config", LEFT.config(B, "", "/lib"));
    m.write("/.pile/left/lib/notes.md", "");
    let layouts: &[&dyn Layout] = &[&Whole, &LEFT];
    let found = m.declarations(&State::Working).unwrap();

    // The whole layout reserves nothing, and is told the left layout's
    // folder, which its home holds: the home excludes it.
    assert!(reserved(layouts, &LEFT).is_empty());
    let homes = homes(&found, layouts);
    let top = homes.homes.iter().find(|h| h.dir == "/.pile").unwrap();
    assert_eq!(top.excludes, ["/.pile/left"]);
    let held: Vec<&str> = top.files.iter().map(|c| c.path.as_str()).collect();
    assert_eq!(
        held,
        ["/.pile/config", "/.pile/intent.md", "/.pile/notes.md"]
    );
    assert!(!top.holds("/.pile/left/lib/notes.md"));
    let s = piles::structure(&homes).unwrap();
    assert_eq!(s.unread_in(s.find("/").unwrap()), ["/.pile/notes.md"]);
    assert_eq!(
        s.unread_in(s.find("/lib").unwrap()),
        ["/.pile/left/lib/notes.md"]
    );

    // Each home's unread file is said once, in its own home.
    let sites = survey(&m, &homes, layouts).unwrap();
    let unread: Vec<(&str, &str)> = (sites.homes.iter())
        .flat_map(|site| {
            (site.findings.iter())
                .filter(|f| f.code == "unread-file")
                .map(|f| (site.home.dir.as_str(), f.file.as_str()))
        })
        .collect();
    assert_eq!(
        unread,
        [
            ("/.pile", "/.pile/notes.md"),
            ("/.pile/left/lib", "/.pile/left/lib/notes.md"),
        ]
    );

    // Read alone, nothing is reserved, and its home holds every file.
    let alone = super::homes(&found, &[&Whole]);
    assert!(alone.homes[0].excludes.is_empty());
    assert!(alone.homes[0].holds("/.pile/left/lib/notes.md"));
}

/// What a finding of the survey's says, for a test to read.
pub(crate) fn codes(findings: &[Finding]) -> Vec<&'static str> {
    findings.iter().map(|f| f.code).collect()
}

#[test]
fn the_home_declaring_a_name_is_found_in_any_layout_and_the_nearest_the_top_is_taken() {
    let id = "a".repeat(32);
    let found = [
        file("/.pile/left/shop/config", &LEFT.config(&id, "", "/s")),
        file("/.pile/left/bare/intent.md", "Why.\n"),
        file("/.pile/right/b/config", &RIGHT.config(&id, "book", "/r")),
        file("/.pile/right/broken/config", "name = broken"),
    ];
    let mut homes = homes(&found, LAYOUTS);
    let dir = |homes: &Homes, name: &str| declaring(homes, name).map(|h| h.dir.clone());
    // By its home's folder in one layout, and by its config in the other.
    assert_eq!(dir(&homes, "shop").as_deref(), Some("/.pile/left/shop"));
    assert_eq!(dir(&homes, "book").as_deref(), Some("/.pile/right/b"));
    // A home with no config, or one that does not read, declares nothing.
    for name in ["bare", "broken", "b", "nowhere"] {
        assert_eq!(dir(&homes, name), None, "{name}");
    }
    // A copy deeper down comes after, wherever it is in the list.
    let mut copy = homes.homes.iter().find(|h| h.path == "/s").unwrap().clone();
    copy.dir = "/dist/copy/.pile/left/shop".to_string();
    homes.homes.insert(0, copy);
    assert_eq!(dir(&homes, "shop").as_deref(), Some("/.pile/left/shop"));
}

#[test]
fn a_name_is_looked_for_among_the_ignored_homes_only_when_one_is_asked() {
    let m = Memory::new();
    assert_eq!(ignored_homes(&m, LAYOUTS, &[]).unwrap(), []);
    // Nothing is ignored in a repository held in memory.
    assert_eq!(ignored_homes(&m, LAYOUTS, &["shop"]).unwrap(), [None]);
}
