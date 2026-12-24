//! Where a repository keeps its piles' declarations: the first stage of
//! every reading, and with the layouts, the only one that asks the storage
//! anything.
//!
//! A layout says where a repository keeps its homes, the folders that hold
//! its piles' declarations, and which path each home covers. Each layout
//! is a [`Layout`], and nothing outside it asks which one a home is in: a
//! home carries its layout's [`Words`], which are all a pile's own checks
//! say of it, and whoever needs more asks the layout of that name. No
//! layout is here: each is a crate of its own that implements the trait,
//! and what layouts of one kind of repository share is a crate of its own
//! too. A repository may mix them.
//!
//! What is here besides is every layout's at once: [`homes`] finds the
//! homes of each among the declaration files and puts them together, and
//! [`survey`] puts together what each says of its homes for doctor, with
//! what no single layout can see, a path two homes declare. It reads the
//! head revision's declarations once, for every layout, and only when a
//! layout asks ([`Ground::head`]): what a clone has is what a layout's
//! history is told against. Whoever reads names its layouts, in the order
//! they are asked. Everything after this stage reads only the homes and
//! their files, never the storage, and never a `.pile/` path of its own
//! making.
//!
//! [`read`] asks the storage for a state's declaration files once, and
//! finds their homes: a command reads a state with it, and hands the homes
//! to crates/piles ([`piles::structure`]), which builds the piles from what
//! they hold, and to each later stage it needs. [`locate`] does both of
//! the steps after the storage at once, for declaration files already in
//! hand.
//!
//! [`ignored_homes`] looks for a pile where [`read`] does not: in the homes
//! on disk that a rule keeps out of the working copy.
//!
//! Nothing here writes, and nothing here reads what an intent or a `.toml`
//! file says. A layout reads its configs' keys only as far as it needs
//! them to say which path a home covers. The keys a config may hold
//! besides the four every config reads are the layouts' ([`keys`]), and so
//! is a key of one layout found in a config of another (`key-not-in-layout`).
//!
//! A layout uses only what is public here, and what its kind of repository
//! shares, and never another layout. The tests here read layouts made up
//! for them, and how real layouts are read together is tested where they
//! meet, with the layouts themselves.

use piles::config::{self, Keys};
use piles::{CONFIG_FILE, Home, Homes, Pile, Structure, Words};
use storage::{Content, IgnoreRule, State, Storage};

mod survey;

pub use survey::{Ground, Head, Site, Sites, finding, problem_at, survey};

/// A way of keeping piles' declarations: where its homes are, how each
/// says which path it covers and which pile it declares, the keys of a
/// config it keeps, what is wrong with that, how a message names it, and
/// how a new one is written.
pub trait Layout {
    /// The words a pile's own checks name its homes by. Every home it
    /// finds carries them, and their name is how the layout is found again.
    fn words(&self) -> &'static Words;

    /// Its name: `in-tree`, `central`.
    fn name(&self) -> &'static str {
        self.words().name
    }

    /// A pile's home, as "a pile's …" names it: `own directory`, `home`.
    fn home(&self) -> &'static str;

    /// A home, as "the …" names it: `the .pile/ directory`,
    /// `the pile's home`.
    fn the_home(&self) -> &'static str;

    /// A home with no config, and more than one, as a count of homes
    /// declaring none names them: `.pile/ directory`, `.pile/ directories`.
    fn homes(&self) -> [&'static str; 2];

    /// Where a home is apart from the directory it covers, what a report
    /// says beside it: why the directory has no home of its own. None for a
    /// layout whose home is in the directory, where a report need not say
    /// where it is.
    fn apart(&self) -> Option<&'static str> {
        None
    }

    /// How a list says to repair an id that piles of only this layout
    /// claim.
    fn copies(&self) -> &'static str;

    /// The sentence that ends a finding about which layout a pile is in:
    /// where moving a pile between layouts is told.
    fn guide(&self) -> &'static str;

    /// A pile of it, as "a key of …'s config" names it: `an in-tree pile`.
    fn a_pile(&self) -> &'static str;

    /// The folders, from the top, it keeps its homes in that no other
    /// layout reads, or holds in a home of its own: `/.pile/piles`.
    fn reserves(&self) -> &'static [&'static str] {
        &[]
    }

    /// Its homes among these declaration files, with a config or without,
    /// and the configs among them in the order they were found, each
    /// config read with keys. A file under one of the folders `reserved`
    /// names is another layout's, and none of its own. Each home with a
    /// config says the path it declares ([`Home::claims`]).
    fn find(&self, found: &[Content], reserved: &[&str], keys: &Keys) -> Homes;

    /// What it finds of its own homes in the working copy, and of those
    /// the head revision has that the working copy is unmaking: where each
    /// is, the files in it nothing reads, and what history says of it.
    fn survey(&self, ground: &Ground) -> Result<Sites, storage::Error>;

    /// The command that removes the home at dir, as a fix spells it.
    fn removal(&self, dir: &str, ground: &Ground) -> Result<String, storage::Error>;

    /// The switch of `pile init` that declares a pile in it, and what the
    /// switch's help says. None for the layout `init` declares in when no
    /// switch is given.
    fn flag(&self) -> Option<(&'static str, &'static str)> {
        None
    }

    /// The keys of a config it keeps, which `set` writes for a pile of it.
    /// A key another layout keeps, and this one does not, is one its
    /// configs may not hold.
    fn keys(&self) -> &'static [Key];

    /// What the refusal of a key no layout keeps says of its keys, after
    /// it names the four every config reads: `, or in-repo-path in place
    /// of name for …`. Empty for a layout that keeps none of its own.
    fn said(&self) -> &'static str {
        ""
    }

    /// What it keeps in place of key, a key of another layout's config,
    /// for a home of its own: what doctor says this pile is, after "and",
    /// and how the fix goes on after the key's line is removed.
    fn kept(&self, key: &str, home: &Home) -> (String, String);

    /// Why `init --set` may not give key, when this layout writes it
    /// itself.
    fn writes(&self, _key: &str) -> Option<String> {
        None
    }

    /// Refuses a new pile of this name before anything is read, when the
    /// layout cannot declare it.
    fn check_new(&self, _name: &str) -> Result<(), Refused> {
        Ok(())
    }

    /// The home a new pile of name, covering path, is written in, with no
    /// files yet, or why the layout cannot declare one there. It does not
    /// hold the folders `reserved` names, which other layouts keep.
    fn new_home(&self, name: &str, path: &str, reserved: &[&str]) -> Result<Home, Refused>;

    /// The config a new pile is written with, whole.
    fn new_config(&self, kind: &str, id: &str, name: &str, path: &str) -> String;

    /// The value `set` writes for key, one of its own ([`Layout::keys`]),
    /// as it is written, or why it cannot be: None is `--forget`, which
    /// takes the key away. It is asked before anything is read.
    fn value(&self, key: &str, value: Option<&str>) -> Result<String, Refused>;

    /// What setting key to value does to a pile of it, or why its config
    /// does not keep that key. An empty value takes the key away.
    fn set(&self, pile: &Pile, key: &str, value: &str) -> Result<Setting, Refused>;
}

/// A key of a config a layout keeps, as `set` offers and asks for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key {
    /// The key: `name`, `in-repo-path`.
    pub name: &'static str,
    /// What it says, as a completion explains it.
    pub help: &'static str,
    /// What `set` takes for it, as its usage names it: `<name>`.
    pub value: &'static str,
}

/// What setting a key does to a pile, as its layout says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Setting {
    /// Where the pile moves to, when the key says which path it covers.
    pub moves: Option<Move>,
}

/// A pile moved to another path by a key of its config.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Move {
    /// The path it covers once the key is set, from the top:
    /// `/services/pay`.
    pub to: String,
    /// What `set` notes when git sees no file under it yet.
    pub when_gone: String,
}

/// What a layout refuses to write, and why: a message, and the commands
/// that would do instead, each with why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    pub why: Why,
    pub message: String,
    pub next: Vec<(String, String)>,
}

/// Which refusal a layout's is. Each mirrors a refusal code of the command
/// line, which answers with it: a layout that needs a refusal of a new
/// kind adds one here and its code there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// The command was run where the layout cannot declare a pile.
    Usage,
    /// The layout names a pile by its home, and was given no name.
    NameRequired,
    /// The layout keeps no such key in a config.
    NotInLayout,
    /// The value is not one the key may say.
    InvalidValue,
}

impl Refused {
    pub fn new(why: Why, message: impl Into<String>) -> Refused {
        Refused {
            why,
            message: message.into(),
            next: Vec::new(),
        }
    }

    pub fn next(mut self, command: impl Into<String>, why: impl Into<String>) -> Refused {
        self.next.push((command.into(), why.into()));
        self
    }
}

/// The folders the layouts other than layout keep their homes in, which
/// layout reads nothing in.
pub fn reserved<'a>(layouts: &[&'a dyn Layout], layout: &dyn Layout) -> Vec<&'a str> {
    layouts
        .iter()
        .filter(|o| o.name() != layout.name())
        .flat_map(|o| o.reserves().iter().copied())
        .collect()
}

/// The keys these layouts keep besides the four every config reads, and
/// what the refusal of any other says of them, as each layout words it.
pub fn keys(layouts: &[&dyn Layout]) -> Keys {
    let mut keys = Keys::default();
    for l in layouts {
        for k in l.keys() {
            if !config::CORE.contains(&k.name) && !keys.more.contains(&k.name) {
                keys.more.push(k.name);
            }
        }
        keys.said.push_str(l.said());
    }
    keys
}

/// The layout of this name among these, which every home's words name.
pub fn named<'a>(layouts: &[&'a dyn Layout], name: &str) -> Option<&'a dyn Layout> {
    layouts.iter().copied().find(|l| l.name() == name)
}

/// Where a repository's piles are: their homes, and the piles they declare.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Located {
    /// Every home, with a config or without, in the order of the paths
    /// they cover.
    pub homes: Homes,
    pub structure: Structure,
}

/// A state's declaration files, and their homes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declarations {
    /// Every declaration file, from the top, in the order the storage
    /// found them.
    pub files: Vec<Content>,
    /// Their homes, in every layout given, as [`homes`] finds them.
    pub homes: Homes,
}

/// Asks the storage once for the declaration files at a state, and finds
/// their homes in these layouts. It reads no config but what a layout
/// needs: the piles are built from the homes later, by whoever needs them
/// ([`piles::structure`]).
pub fn read(
    storage: &dyn Storage,
    at: &State,
    layouts: &[&dyn Layout],
) -> Result<Declarations, storage::Error> {
    let files = storage.declarations(at)?;
    let homes = homes(&files, layouts);
    Ok(Declarations { files, homes })
}

/// The homes of these declaration files, in every one of these layouts, in
/// the order of the paths they cover, two homes of one path by their
/// folders. Each layout is told the folders the others reserve, and every
/// config is read with the keys every layout keeps.
pub fn homes(found: &[Content], layouts: &[&dyn Layout]) -> Homes {
    let keys = keys(layouts);
    let each: Vec<Homes> = layouts
        .iter()
        .map(|l| l.find(found, &reserved(layouts, *l), &keys))
        .collect();
    let mut all = Homes {
        keys,
        ..Homes::default()
    };
    for found in &each {
        all.homes.extend(found.homes.iter().cloned());
        all.nested.extend(found.nested.iter().cloned());
        all.unhomed.extend(found.unhomed.iter().cloned());
    }
    all.homes
        .sort_by(|a, b| a.path.cmp(&b.path).then_with(|| a.dir.cmp(&b.dir)));
    // The configs in the order they were found, whichever layout keeps
    // them, so the first that cannot be read is the one named.
    for c in found {
        if each.iter().any(|h| h.configs.contains(&c.path)) {
            all.configs.push(c.path.clone());
        }
    }
    all
}

/// The homes of these declaration files, in these layouts, and the piles
/// they declare. It fails whole when one config cannot be read, as
/// [`piles::structure`] does. A reader that needs the files too asks
/// [`read`] for them once, and passes them here.
pub fn locate(found: &[Content], layouts: &[&dyn Layout]) -> Result<Located, piles::Error> {
    let homes = homes(found, layouts);
    let structure = piles::structure(&homes)?;
    Ok(Located { homes, structure })
}

/// A home on disk that a rule keeps out of the working copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IgnoredHome {
    pub home: Home,
    /// The rule that keeps its config out.
    pub rule: IgnoreRule,
}

/// For each name, in the order asked, the home that declares a pile of that
/// name and that a rule keeps out of the working copy. None for a name no
/// such home declares.
///
/// The storage looks through every ignored directory for them, so this is
/// asked only of names no pile answers to, and asks nothing when given none.
pub fn ignored_homes(
    storage: &dyn Storage,
    layouts: &[&dyn Layout],
    names: &[&str],
) -> Result<Vec<Option<IgnoredHome>>, storage::Error> {
    if names.is_empty() {
        return Ok(Vec::new());
    }
    let homes = homes(&storage.ignored_declarations()?, layouts);
    (names.iter())
        .map(|name| {
            let Some(home) = declaring(&homes, name) else {
                return Ok(None);
            };
            let rule = storage.ignored(&[&home.file(CONFIG_FILE)])?.pop().flatten();
            Ok(rule.map(|rule| IgnoredHome {
                home: home.clone(),
                rule,
            }))
        })
        .collect()
}

/// The home among these that declares a pile of this name, by the name its
/// layout gives it or the one its config says. Of more than one, it is the
/// one nearest the top: a copy is most often deeper.
fn declaring<'a>(homes: &'a Homes, name: &str) -> Option<&'a Home> {
    let declares = |home: &&Home| {
        home.get(CONFIG_FILE)
            .is_some_and(|config| match &home.name {
                Some(given) => given == name,
                None => config::parse(&config.bytes, &homes.keys).is_ok_and(|c| c.name == name),
            })
    };
    (homes.homes.iter())
        .filter(declares)
        .min_by_key(|h| h.dir.matches('/').count())
}

#[cfg(test)]
mod tests;
