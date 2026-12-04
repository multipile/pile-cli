use std::ffi::OsStr;

use clap::{Arg, ArgAction, ArgMatches, Command};
use clap_complete::engine::{ArgValueCompleter, CompletionCandidate};
use serde_json::json;

use piles::config::{self, KEY_ID, KEY_KIND, KEY_NAME, KEY_VERSION};
use piles::{Pile, Structure};
use storage::{State, Subtree};

use super::{Out, Result, name_of, open, say, switch, target};
use crate::exit::{Code, Refusal};
use crate::repository::{LAYOUTS, layout_of};
use crate::write::replace;

pub(super) fn command() -> Command {
    Command::new("set")
        .about("Set the name or the in-repo-path in a pile's config")
        .long_about(
            "Set a key in a pile's config. set writes two keys, each of one layout\n\
             (pile guide gitpile-layouts):\n  \
             - name, of a pile declared in the tree: the word the pile is typed and\n    \
             shown by, as @lib or lib. Setting it replaces what the line said, and\n    \
             --forget takes it away, so the pile is typed and shown by its path.\n  \
             - in-repo-path, of a central pile: the path it covers, from the top of\n    \
             the repository, written without :/, such as services/billing. It is\n    \
             never empty, never climbs with .., never points into a .pile/, and\n    \
             never names a file: a pile covers a directory. When git sees no file\n    \
             under it yet, set writes it, and says so: doctor reports path-gone,\n    \
             or path-moved, until there is one.\n\n\
             A central pile's name is the name of its home's folder, so set refuses\n\
             to set it, and says the git mv that renames the folder. An in-tree pile\n\
             has no in-repo-path: its path is the folder its .pile/ is in.\n\n\
             The other keys are not set:\n  \
             - kind and version are what this binary writes\n  \
             - id is minted once, and is what says a pile is the same pile after a\n    \
             move\n\n\
             A name is lowercase letters, digits and hyphens, and begins with a\n\
             letter. So it is never a number, never reads as a path, and has no\n\
             colon. No other pile may claim it already: a name two piles claim\n\
             names neither. Nor may another pile have the path an in-repo-path\n\
             names: a path is one pile's.\n\n\
             set rewrites the one line, and leaves the rest of the file exactly as it\n\
             was, comments and order included. It writes nothing, and says so, when\n\
             the line already says what was asked. Commit the changed config: the\n\
             change reaches a clone in the same file the id does.\n\n\
             The pile is the one named, or the one you are in.",
        )
        .override_usage(
            "pile set name <name> [pile]\n       pile set --forget name [pile]\n       \
             pile set in-repo-path <path> [pile]",
        )
        .after_help(format!(
            "Examples:\n  \
             pile set name lib :/packages/lib             name a pile\n  \
             pile set name lib                          the pile you are in\n  \
             pile set --forget name @lib                take the name away\n  \
             pile set in-repo-path services/pay @billing  a central pile's directory moved\n\n\
             Refusals:\n  \
             unknown-key              2  the keys set writes are name and in-repo-path\n  \
             not-settable             2  kind, version and id are not set\n  \
             invalid-value            2  what a name or an in-repo-path may be, or a path is a file\n  \
             not-in-layout            1  the key is not one of the pile's layout: the message says why\n  \
             name-taken               1  another pile claims the name: choose another\n  \
             already-a-pile           1  another pile has the path an in-repo-path names\n  \
             write-failed             1  the message says what the system said\n{}",
            target::REFUSALS
        ))
        .arg(
            Arg::new("key")
                .hide(true)
                .add(ArgValueCompleter::new(keys)),
        )
        .arg(
            Arg::new("args")
                .num_args(0..)
                .action(ArgAction::Append)
                .hide(true),
        )
        .arg(switch("forget", "take the name away instead"))
}

/// The keys set writes, that start with what was typed.
fn keys(current: &OsStr) -> Vec<CompletionCandidate> {
    let typed = current.to_string_lossy();
    (LAYOUTS.iter())
        .flat_map(|l| l.keys().iter())
        .filter(|key| key.name.starts_with(typed.as_ref()))
        .map(|key| CompletionCandidate::new(key.name).help(Some(key.help.into())))
        .collect()
}

/// Refuses a key set and `init --set` do not write: set writes each key a
/// layout keeps for it. `init` refuses a key a layout writes itself.
pub(super) fn check_key(key: &str) -> Result {
    let keys: Vec<&str> = (LAYOUTS.iter())
        .flat_map(|l| l.keys().iter().map(|k| k.name))
        .collect();
    if keys.contains(&key) {
        return Ok(());
    }
    let keys = keys.join(" and ");
    if [KEY_KIND, KEY_VERSION, KEY_ID].contains(&key) {
        return Err(Refusal::new(
            Code::NotSettable,
            format!(
                "{key} is written by pile init and never changed. The keys set writes are \
                 {keys}"
            ),
        ));
    }
    Err(Refusal::new(
        Code::UnknownKey,
        format!("{key:?} is not a key set writes. The keys set writes are {keys}"),
    ))
}

/// Refuses a name a pile other than `me` claims already.
pub(super) fn name_free(s: &Structure, name: &str, me: Option<&str>) -> Result {
    if let Some(taken) = s
        .by_name(name)
        .into_iter()
        .find(|p| Some(p.path.as_str()) != me)
    {
        return Err(Refusal::new(
            Code::NameTaken,
            format!(
                "{} is claimed by {} already, and a name names one pile",
                piles::typed(name),
                piles::shown(&taken.path)
            ),
        ));
    }
    Ok(())
}

/// The layout that keeps key, and the key as it keeps it: the one that
/// says what a value of it may be.
fn owner(key: &str) -> Option<(&'static dyn layout::Layout, &'static layout::Key)> {
    LAYOUTS
        .iter()
        .find_map(|l| Some((*l, l.keys().iter().find(|k| k.name == key)?)))
}

/// The result is the pile as it is now, `name` (or `null`), `path` and
/// `id`; `key`, which is `name` or `in-repo-path`; `value`, what it says
/// now, or `null` after `--forget`; `was`, what it said before, or `null`;
/// `written`, `false` when the line already said it; for a key that moves
/// the pile, such as `in-repo-path`, `path_gone`, `true` when git sees no
/// file under the path yet; and `to_commit`, the config's path as git
/// spells it, with `why`, or empty when nothing was written.
pub(super) fn run(m: &ArgMatches, out: &mut Out) -> Result {
    let forget = m.get_flag("forget");
    let args: Vec<String> = (m.get_one::<String>("key").into_iter())
        .chain(m.get_many::<String>("args").into_iter().flatten())
        .cloned()
        .collect();
    let usage = |key: &layout::Key| {
        if forget {
            format!("{} [pile]", key.name)
        } else {
            format!("{} {} [pile]", key.name, key.value)
        }
    };
    let Some(key) = args.first() else {
        // The first key of the first layout, as the usage names it.
        let first = &LAYOUTS[0].keys()[0];
        return Err(Refusal::new(
            Code::Usage,
            format!(
                "pile set takes {}: say which key, and what it is to say",
                usage(first)
            ),
        ));
    };
    check_key(key)?;
    let key = key.as_str();
    let (owner, keyed) = owner(key).expect("a key set writes is a layout's");
    let (value, rest) = if forget {
        (owner.value(key, None)?, &args[1..])
    } else {
        let Some(value) = args.get(1) else {
            let what = keyed.value.trim_start_matches('<').trim_end_matches('>');
            return Err(Refusal::new(
                Code::Usage,
                format!(
                    "pile set takes {}: say what the {what} is to be",
                    usage(keyed)
                ),
            ));
        };
        (owner.value(key, Some(value))?, &args[2..])
    };
    if rest.len() > 1 {
        return Err(Refusal::new(
            Code::Usage,
            format!(
                "pile set takes {}, and was given {} arguments",
                usage(keyed),
                args.len()
            ),
        ));
    }

    let r = open()?;
    let reading = r.read(&State::Working)?;
    let s = target::declared(&r, &reading)?;
    let pile = target::chosen(&r, s, rest.first().map(String::as_str))?;
    // What the key does to a pile of its layout, or why its layout does
    // not keep it.
    let setting = layout_of(pile.layout).set(pile, key, &value)?;
    // Whether git sees no file under the new path yet.
    let mut gone = false;
    let path = if let Some(to) = &setting.moves {
        let path = to.to.clone();
        if let Some(other) = s.find(&path).filter(|p| p.home != pile.home) {
            return Err(Refusal::new(
                Code::AlreadyAPile,
                format!(
                    "{} is {} already, and a path is one pile's",
                    piles::shown(&path),
                    other.handle()
                ),
            )
            .next(
                format!("pile show {}", piles::shown(&path)),
                "prints the pile that has it",
            ));
        }
        // A pile covers a directory: a path that is a file is refused.
        let seen = r.storage().files(&State::Working, &Subtree::new(&path))?;
        let on_disk = r.top()?.join(path.trim_start_matches('/'));
        if seen.iter().any(|f| f.path == path) || on_disk.is_file() {
            return Err(Refusal::new(
                Code::InvalidValue,
                format!(
                    "{} is a file, and a pile covers a directory",
                    piles::shown(&path)
                ),
            ));
        }
        gone = seen.is_empty();
        path
    } else {
        if key == KEY_NAME && !forget {
            name_free(s, &value, Some(&pile.path))?;
        }
        pile.path.clone()
    };
    let file = pile.config_path();
    // The config as the reading found it: the one the pile was read from.
    let content = (reading.homes().homes.iter())
        .find(|h| h.dir == pile.home)
        .and_then(|h| h.get(piles::CONFIG_FILE))
        .ok_or_else(|| Refusal::new(Code::Failed, format!("{file} is not there to rewrite")))?;
    let content = String::from_utf8_lossy(&content.bytes);
    let git_file = file.trim_start_matches('/').to_string();
    let config = piles::shown(&file);
    let changed = match config::set_line(&content, key, &value, &[KEY_ID]) {
        Some(new) => {
            replace(&r.top()?.join(&git_file), &new)?;
            true
        }
        None => false,
    };
    let why = if setting.moves.is_some() {
        "the path reaches a clone in the same file the id does"
    } else {
        "the name reaches a clone in the same file the id does"
    };
    let to_commit = if changed {
        json!([{"path": config, "why": why}])
    } else {
        json!([])
    };
    if let Some(to) = &setting.moves {
        let was = pile.value(key);
        moved(out, pile, key, &path, was, changed, &config);
        if gone {
            putln!(out, "\nnote: {}", to.when_gone);
        }
        out.result(json!({
            "name": name_of(&pile.name),
            "path": piles::shown(&path),
            "id": pile.id,
            "key": key,
            "value": value,
            "was": was,
            "written": changed,
            "path_gone": gone,
            "to_commit": to_commit,
        }));
        return Ok(());
    }
    report(out, pile, &value, forget, changed, &config);
    out.result(json!({
        "name": name_of(&value),
        "path": piles::shown(&path),
        "id": pile.id,
        "key": KEY_NAME,
        "value": name_of(&value),
        "was": name_of(&pile.name),
        "written": changed,
        "to_commit": to_commit,
    }));
    Ok(())
}

/// What set says it did when the key moved the pile.
fn moved(
    out: &mut Out,
    pile: &Pile,
    key: &str,
    path: &str,
    was: Option<&str>,
    changed: bool,
    file: &str,
) {
    if !changed {
        putln!(
            out,
            "{} covers {} already, and nothing was written",
            pile.handle(),
            piles::shown(path)
        );
        return;
    }
    putln!(out, "{}", piles::heading(&pile.name, path, pile.short_id()));
    if let Some(was) = was.filter(|w| !w.is_empty()) {
        say(out, "was", &format!("{key} = {was}"));
    }
    putln!(
        out,
        "\n{file} is changed, and should be committed: the path\n\
         reaches a clone in the same file the id does."
    );
}

fn report(out: &mut Out, pile: &Pile, value: &str, forget: bool, changed: bool, file: &str) {
    if !changed {
        if forget {
            putln!(
                out,
                "{} has no name, and is typed and shown by its path",
                piles::shown(&pile.path)
            );
        } else {
            putln!(
                out,
                "{} is {} already, and nothing was written",
                piles::shown(&pile.path),
                piles::typed(value)
            );
        }
        return;
    }
    putln!(
        out,
        "{}",
        piles::heading(value, &pile.path, pile.short_id())
    );
    if !pile.name.is_empty() {
        say(out, "was", &piles::typed(&pile.name));
    }
    if forget {
        putln!(
            out,
            "\nit is typed and shown by its path now, which is {}.",
            piles::shown(&pile.path)
        );
    }
    putln!(
        out,
        "\n{file} is changed, and should be committed: the name\n\
         reaches a clone in the same file the id does."
    );
}
