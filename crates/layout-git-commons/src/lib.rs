//! What every layout kept in a git repository shares: the checks against
//! the head revision, which is what a clone has, and the files git sees
//! that no layout reads but each must warn of.
//!
//! A clone has what the head revision has, so whether a pile is committed
//! and whether it is being unmade are read off it ([`site`]). Another
//! repository inside this one, and a `.pile` that is a file, are seen
//! among the files git sees ([`loose`]). None of it says where a layout
//! keeps its homes: each layout says that itself, and asks this for what
//! history says of them. What only one git layout needs, such as where git
//! saw a folder move, is that layout's own.
//!
//! It is a crate of its own, beside crates/layout, so that crates/layout
//! knows no layout, and a layout kept anywhere but in a git repository
//! need not have this. Each git layout uses only what is public here and
//! in crates/layout, and never another layout.

use piles::doctor::{Finding, Severity};
use piles::{CONFIG_FILE, Home, PILE_DIR, join, shown};
use storage::{File, FileKind};

use layout::{Ground, Layout, Site, finding};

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
/// its layout says of it, not_a_pile, when it never was.
pub fn site(
    ground: &Ground,
    home: &Home,
    mut findings: Vec<Finding>,
    not_a_pile: impl FnOnce(&Home) -> Finding,
) -> Result<Site, storage::Error> {
    let config_file = home.file(CONFIG_FILE);
    let committed = ground.head()?.files.contains(&config_file);
    let configured = home.get(CONFIG_FILE).is_some();
    if !configured {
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
