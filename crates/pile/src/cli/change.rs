//! The change a command answers for: what differs between two revisions,
//! named as git diff names them, arranged by the piles declared at the
//! second side.
//!
//! `pile gitdiff` and `pile impact` answer for the same change, by the same
//! piles. So how the revisions are typed, what each refusal says, which
//! state the piles are read at and which changes count are all here, once.

use clap::{Arg, ArgAction, ArgMatches};
use serde_json::{Map, Value, json};

use storage::{Change, ChangeKind, Revision, State, Storage};

use super::{Out, Result};
use crate::exit::{Code, Refusal};

/// The argument that takes the revisions.
pub(super) fn arg() -> Arg {
    Arg::new("revisions")
        .value_name("revision")
        .num_args(0..)
        .action(ArgAction::Append)
}

/// The forms the revisions are typed in, as a help lists them, for the
/// command of that name.
pub(super) fn forms(command: &str) -> String {
    let pad = " ".repeat("gitdiff".len().saturating_sub(command.len()));
    format!(
        "  pile {command}              {pad}HEAD and the working copy\n  \
         pile {command} <a>          {pad}a and the working copy\n  \
         pile {command} <a> <b>      {pad}a and b\n  \
         pile {command} <a>..<b>     {pad}a and b, the same\n  \
         pile {command} <a>...<b>    {pad}where b left a, their merge base, and b\n\
         A side left out of .. or ... is HEAD. So a pull request into main is\n\
         main...HEAD: what reached main after the branch left it is not part of\n\
         the change."
    )
}

/// The refusals of a command that reads a change, as its help lists them.
pub(super) const REFUSALS: &str = "  \
     usage                    2  more than two revisions, or a range and a revision\n  \
     unknown-revision         2  a side names no revision: git fetch, or name another\n  \
     no-shared-history        1  the two sides of ... share no revision\n  \
     no-piles                 1  the repository declares no pile: pile init declares one\n  \
     unreadable-config        1  a pile's config is wrong: the message names the line\n  \
     path-claimed-twice       1  two homes declare one path: pile doctor says how to keep one";

/// The revisions as they were typed: the first side, the second (None for
/// the working copy), and whether it was `...`.
pub(super) struct Named {
    from: String,
    to: Option<String>,
    merge_base: bool,
}

/// The revisions a command of that name was given, read the way git diff
/// reads them. It opens nothing, so a command asks it first: how the
/// revisions are typed is refused before where the command runs is.
pub(super) fn revisions(command: &str, m: &ArgMatches) -> Result<Named> {
    let args: Vec<&String> = m
        .get_many::<String>("revisions")
        .into_iter()
        .flatten()
        .collect();
    named(command, &args)
}

fn named(command: &str, args: &[&String]) -> Result<Named> {
    let side = |s: &str| {
        if s.is_empty() {
            "HEAD".to_string()
        } else {
            s.to_string()
        }
    };
    let range = |s: &str| s.contains("..");
    match args {
        [] => Ok(Named {
            from: "HEAD".into(),
            to: None,
            merge_base: false,
        }),
        [one] => {
            if let Some((a, b)) = one.split_once("...") {
                Ok(Named {
                    from: side(a),
                    to: Some(side(b)),
                    merge_base: true,
                })
            } else if let Some((a, b)) = one.split_once("..") {
                Ok(Named {
                    from: side(a),
                    to: Some(side(b)),
                    merge_base: false,
                })
            } else {
                Ok(Named {
                    from: one.to_string(),
                    to: None,
                    merge_base: false,
                })
            }
        }
        [a, b] if !range(a) && !range(b) => Ok(Named {
            from: a.to_string(),
            to: Some(b.to_string()),
            merge_base: false,
        }),
        [_, _] => Err(Refusal::new(
            Code::Usage,
            format!("pile {command} takes a range, a..b or a...b, or two revisions, and not both"),
        )),
        many => Err(Refusal::new(
            Code::Usage,
            format!(
                "pile {command} takes two revisions at most, and was given {}",
                many.len()
            ),
        )),
    }
}

/// Where the change starts and ends.
pub(super) struct Ends {
    named: Named,
    /// The first side.
    from: Revision,
    /// Where the second side left the first, with `...`.
    merge_base: Option<Revision>,
    /// The second side, or None for the working copy.
    to: Option<Revision>,
}

impl Ends {
    /// The ends of the change the revisions name, each side resolved.
    pub(super) fn read(named: Named, storage: &dyn Storage) -> Result<Ends> {
        let from = storage.resolve(&named.from)?;
        let to = match &named.to {
            Some(name) => Some(storage.resolve(name)?),
            None => None,
        };
        let merge_base = if named.merge_base {
            let b = to.as_ref().expect("a ... range has a second side");
            let base = storage.merge_base(&from, b)?.ok_or_else(|| {
                Refusal::new(
                    Code::NoSharedHistory,
                    format!(
                        "{} and {} share no revision, so there is no merge base to compare from",
                        named.from,
                        named.to.as_deref().unwrap_or_default()
                    ),
                )
                .next(
                    "git log --oneline --graph --all",
                    "shows how the branches are related",
                )
            })?;
            Some(base)
        } else {
            None
        };
        Ok(Ends {
            named,
            from,
            merge_base,
            to,
        })
    }

    /// The second side as a state of the repository: where the piles are
    /// read, and what the change is measured to.
    pub(super) fn state(&self) -> State {
        match &self.to {
            Some(rev) => State::At(rev.clone()),
            None => State::Working,
        }
    }

    /// What differs between the two ends. As in git diff, an untracked file
    /// is no part of it.
    pub(super) fn changes(&self, storage: &dyn Storage) -> Result<Vec<Change>> {
        let mut changes = storage.changes(Some(self.start()), &self.state())?;
        changes.retain(|c| c.kind != ChangeKind::Untracked);
        Ok(changes)
    }

    /// The revisions as they were typed, to type them again after another
    /// command: empty, `a`, `a..b` or `a...b`.
    pub(super) fn typed(&self) -> String {
        match (&self.named.to, self.named.merge_base) {
            (None, _) if self.named.from == "HEAD" => String::new(),
            (None, _) => self.named.from.clone(),
            (Some(to), true) => format!("{}...{to}", self.named.from),
            (Some(to), false) => format!("{}..{to}", self.named.from),
        }
    }

    /// The revision the change is measured from.
    pub(super) fn start(&self) -> &Revision {
        self.merge_base.as_ref().unwrap_or(&self.from)
    }

    /// The first side, as it was typed.
    pub(super) fn first_name(&self) -> &str {
        &self.named.from
    }

    /// The first side.
    pub(super) fn first(&self) -> &Revision {
        &self.from
    }

    /// Where the second side left the first, with `...`.
    pub(super) fn merge_base(&self) -> Option<&Revision> {
        self.merge_base.as_ref()
    }

    /// The second side, or None for the working copy.
    pub(super) fn to(&self) -> Option<&Revision> {
        self.to.as_ref()
    }

    /// The second side's name, or the working copy.
    pub(super) fn to_name(&self) -> &str {
        self.named.to.as_deref().unwrap_or("the working copy")
    }

    /// The two lines a text answer opens with: where the change is from,
    /// and where it is to.
    pub(super) fn report(&self, out: &mut Out) {
        match &self.merge_base {
            Some(base) => putln!(
                out,
                "from  {}  where {} left {}",
                piles::short(base.as_str()),
                self.to_name(),
                self.named.from
            ),
            None => putln!(
                out,
                "from  {}  {}",
                piles::short(self.from.as_str()),
                self.named.from
            ),
        }
        match &self.to {
            Some(to) => putln!(
                out,
                "to    {}  {}",
                piles::short(to.as_str()),
                self.to_name()
            ),
            None => putln!(out, "to    the working copy"),
        }
    }

    /// The keys a result opens with: `from`, the first side, `name` as
    /// typed and `revision`; `merge_base`, where the second side left the
    /// first with `...`, or `null`; and `to`, the second side, `name` and
    /// `revision`, or `null` for the working copy.
    pub(super) fn result(&self) -> Map<String, Value> {
        let mut out = Map::new();
        out.insert(
            "from".into(),
            json!({
                "name": self.named.from,
                "revision": self.from.as_str(),
            }),
        );
        out.insert(
            "merge_base".into(),
            json!(self.merge_base.as_ref().map(Revision::as_str)),
        );
        out.insert(
            "to".into(),
            json!(self.to.as_ref().map(|t| json!({
                "name": self.named.to,
                "revision": t.as_str(),
            }))),
        );
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn revisions_are_read_as_git_diff_reads_them() {
        let read = |args: &[&str]| {
            let owned: Vec<String> = args.iter().map(|s| s.to_string()).collect();
            let refs: Vec<&String> = owned.iter().collect();
            named("gitdiff", &refs).map(|n| (n.from, n.to, n.merge_base))
        };
        let s = |x: &str| x.to_string();
        assert_eq!(read(&[]).ok(), Some((s("HEAD"), None, false)));
        assert_eq!(read(&["main"]).ok(), Some((s("main"), None, false)));
        assert_eq!(
            read(&["main", "work"]).ok(),
            Some((s("main"), Some(s("work")), false))
        );
        assert_eq!(
            read(&["main..work"]).ok(),
            Some((s("main"), Some(s("work")), false))
        );
        assert_eq!(
            read(&["main...work"]).ok(),
            Some((s("main"), Some(s("work")), true))
        );
        assert_eq!(
            read(&["main..."]).ok(),
            Some((s("main"), Some(s("HEAD")), true))
        );
        assert_eq!(
            read(&["..work"]).ok(),
            Some((s("HEAD"), Some(s("work")), false))
        );
        assert!(read(&["a..b", "c"]).is_err());
        assert!(read(&["a", "b", "c"]).is_err());
    }

    #[test]
    fn a_refusal_names_the_command_that_was_typed() {
        let owned = ["a..b".to_string(), "c".to_string()];
        let refs: Vec<&String> = owned.iter().collect();
        let refused = named("impact", &refs).err().map(|r| r.message);
        assert_eq!(
            refused.as_deref(),
            Some("pile impact takes a range, a..b or a...b, or two revisions, and not both")
        );
    }
}
