use std::ffi::OsStr;

use clap::{Arg, ArgAction, ArgMatches, Command};
use clap_complete::engine::{ArgValueCompleter, CompletionCandidate};
use serde_json::json;

use piles::config::{self, KEY_ID, KEY_IN_REPO_PATH, KEY_KIND, KEY_NAME, KEY_VERSION};
use piles::{Layout, Pile, Structure};
use storage::{State, Subtree};

use super::{Out, Result, name_of, open, say, switch, target};
use crate::exit::{Code, Refusal};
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
    [
        (KEY_NAME, "the name of a pile declared in the tree"),
        (KEY_IN_REPO_PATH, "the path a central pile covers"),
    ]
    .into_iter()
    .filter(|(key, _)| key.starts_with(typed.as_ref()))
    .map(|(key, help)| CompletionCandidate::new(key).help(Some(help.into())))
    .collect()
}

/// Refuses a key set and `init --set` do not write. `init` refuses
/// `in-repo-path` itself, since it writes it.
pub(super) fn check_key(key: &str) -> Result {
    if key == KEY_NAME || key == KEY_IN_REPO_PATH {
        return Ok(());
    }
    if [KEY_KIND, KEY_VERSION, KEY_ID].contains(&key) {
        return Err(Refusal::new(
            Code::NotSettable,
            format!(
                "{key} is written by pile init and never changed. The keys set writes are \
                 {KEY_NAME} and {KEY_IN_REPO_PATH}"
            ),
        ));
    }
    Err(Refusal::new(
        Code::UnknownKey,
        format!(
            "{key:?} is not a key set writes. The keys set writes are {KEY_NAME} and \
             {KEY_IN_REPO_PATH}"
        ),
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

/// The result is the pile as it is now, `name` (or `null`), `path` and
/// `id`; `key`, which is `name` or `in-repo-path`; `value`, what it says
/// now, or `null` after `--forget`; `was`, what it said before, or `null`;
/// `written`, `false` when the line already said it; for `in-repo-path`,
/// `path_gone`, `true` when git sees no file under the path yet; and
/// `to_commit`, the
/// config's path as git spells it, with `why`, or empty when nothing was
/// written.
pub(super) fn run(m: &ArgMatches, out: &mut Out) -> Result {
    let forget = m.get_flag("forget");
    let args: Vec<String> = (m.get_one::<String>("key").into_iter())
        .chain(m.get_many::<String>("args").into_iter().flatten())
        .cloned()
        .collect();
    let usage = |key: &str| match (forget, key) {
        (true, _) => "name [pile]",
        (false, KEY_IN_REPO_PATH) => "in-repo-path <path> [pile]",
        _ => "name <name> [pile]",
    };
    let Some(key) = args.first() else {
        return Err(Refusal::new(
            Code::Usage,
            format!(
                "pile set takes {}: say which key, and what it is to say",
                usage(KEY_NAME)
            ),
        ));
    };
    check_key(key)?;
    let key = key.as_str();
    let path_key = key == KEY_IN_REPO_PATH;
    if forget && path_key {
        return Err(Refusal::new(
            Code::InvalidValue,
            format!(
                "{KEY_IN_REPO_PATH} is not taken away: it says which path a central pile covers"
            ),
        ));
    }
    let (value, rest) = if forget {
        (String::new(), &args[1..])
    } else {
        let Some(value) = args.get(1) else {
            let what = if path_key { "path" } else { "name" };
            return Err(Refusal::new(
                Code::Usage,
                format!(
                    "pile set takes {}: say what the {what} is to be",
                    usage(key)
                ),
            ));
        };
        if path_key {
            config::in_repo_path(value).map_err(|e| Refusal::new(Code::InvalidValue, e))?;
        } else {
            config::check_name(value).map_err(|e| Refusal::new(Code::InvalidValue, e))?;
        }
        (value.trim_end_matches('/').to_string(), &args[2..])
    };
    if rest.len() > 1 {
        return Err(Refusal::new(
            Code::Usage,
            format!(
                "pile set takes {}, and was given {} arguments",
                usage(key),
                args.len()
            ),
        ));
    }

    let r = open()?;
    let reading = r.read(&State::Working)?;
    let s = target::declared(&r, &reading)?;
    let pile = target::chosen(&r, s, rest.first().map(String::as_str))?;
    in_layout(pile, key, &value)?;
    // Whether git sees no file under the new path yet.
    let mut gone = false;
    let path = if path_key {
        let path = format!("/{value}");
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
        if seen.iter().any(|f| f.path == path) || r.top()?.join(&value).is_file() {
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
        if !forget {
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
    let why = if path_key {
        "the path reaches a clone in the same file the id does"
    } else {
        "the name reaches a clone in the same file the id does"
    };
    let to_commit = if changed {
        json!([{"path": config, "why": why}])
    } else {
        json!([])
    };
    if path_key {
        let was = pile.in_repo_path.clone().unwrap_or_default();
        moved(out, pile, &path, &was, changed, &config);
        if gone {
            putln!(
                out,
                "\nnote: git sees no file under {} yet, so pile doctor reports path-gone\n\
                 or path-moved until there is one.",
                piles::shown(&path)
            );
        }
        out.result(json!({
            "name": name_of(&pile.name),
            "path": piles::shown(&path),
            "id": pile.id,
            "key": KEY_IN_REPO_PATH,
            "value": value,
            "was": pile.in_repo_path,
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

/// Refuses a key the pile's layout does not keep in its config. A central
/// pile is renamed by moving its home, which the refusal spells out.
fn in_layout(pile: &Pile, key: &str, value: &str) -> Result {
    let guide = (
        "pile guide gitpile-layouts",
        "says what each layout keeps where, and how a pile moves between them",
    );
    match (pile.layout, key) {
        (Layout::InTree, KEY_IN_REPO_PATH) => Err(Refusal::new(
            Code::NotInLayout,
            format!(
                "{} is declared in the tree, so it has no {KEY_IN_REPO_PATH}: its path is the \
                 folder its .pile/ is in",
                pile.handle()
            ),
        )
        .next(guide.0, guide.1)),
        (Layout::Central, KEY_NAME) => {
            let home = pile.home.trim_start_matches('/');
            let new = if value.is_empty() { "<name>" } else { value };
            let to = layout::gitpile::central_home(new, "").dir;
            Err(Refusal::new(
                Code::NotInLayout,
                format!(
                    "{} is a central pile, whose name is its home's folder, {}, and is never \
                     taken away. It is renamed by moving the folder",
                    pile.handle(),
                    piles::shown(&pile.home)
                ),
            )
            .next(
                format!("git mv {home} {}", to.trim_start_matches('/')),
                "renames the pile: its id, and so every link to it, stays",
            )
            .next(guide.0, guide.1))
        }
        _ => Ok(()),
    }
}

/// What set in-repo-path says it did.
fn moved(out: &mut Out, pile: &Pile, path: &str, was: &str, changed: bool, file: &str) {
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
    if !was.is_empty() {
        say(out, "was", &format!("{KEY_IN_REPO_PATH} = {was}"));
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
