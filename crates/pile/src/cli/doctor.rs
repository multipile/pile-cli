use clap::{ArgMatches, Command};
use serde_json::{Map, Value, json};

use layout_git_commons::{FILE_IGNORED, Ignored, track};
use piles::config::{self, Keys};
use piles::doctor::{self, Finding, Is, Row, Severity, Survey};
use piles::{CONFIG_FILE, Home, INTENT_FILE, Pile, shown};
use storage::State;

use super::{Declared, Out, Result, name_of, no_args, no_positional, open, plural, say, switch};
use crate::exit::{Code, Refusal};
use crate::repository::{LAYOUTS, Repository, layout_of};

/// How much of a headline the text prints, without --full.
const HEADLINE: usize = 64;

pub(super) fn command() -> Command {
    Command::new("doctor")
        .about("Say what every pile is, and what is wrong with any of them")
        .long_about(
            "Say what every pile is, and what is wrong with any of them. doctor is the\n\
             one command with a verdict: it exits 1 when it finds a problem, and it\n\
             must exit 0 before you commit.\n\n\
             doctor reads the whole working copy, from anywhere in it, and takes no\n\
             pile: a problem in a pile you did not touch is still one to raise before\n\
             you commit. It is the one command that does not refuse over a config it\n\
             cannot read, because reporting a broken pile is what it is for. So when\n\
             another command refuses, run doctor to find out why. doctor writes\n\
             nothing. It reads what piles are (their configs, their intents and where\n\
             they sit) and what the .toml files in each home declare: types, nodes,\n\
             links and a pile's own values, each checked against the format\n\
             (pile guide declarations), and the diagrams in each home's diagrams/,\n\
             each held to its format and to what it says of the graph: the node a\n\
             box stands for, the link a line does, and what the diagram should show\n\
             (pile guide diagrams, pile guide diagram-includes). It never reads a\n\
             pile's other files.\n\n\
             pile sees only the files git sees. doctor looks on disk for a declaration\n\
             git ignores, and names the rule and the git add -f that has git track it:\n\
             in each home git sees, in .pile/piles/, and in a .pile/ of each directory\n\
             git sees files in. In a directory git ignores whole, such as build output,\n\
             a .pile/ may be another project's copy, so doctor names one there only\n\
             when a link names its pile and finds none.\n\n\
             --diagrams checks the diagrams and nothing else. Its report has a block\n\
             for each diagram, in path order, headed by its name and its file, then\n\
             the pile that keeps it and a line for each finding, and it exits 1 when\n\
             a diagram has a problem.\n\n\
             A diagram is held to the graph only when every pile's config reads. While\n\
             one does not, doctor reports that, and of a diagram only what its file\n\
             alone shows.\n\n\
             The report has a block for each pile's home, in path order: a .pile/\n\
             directory, or a folder of .pile/piles/ for a pile declared centrally\n\
             (pile guide gitpile-layouts). A block is headed by the pile as every\n\
             report heads it, then:\n  \
             - parent: the pile it sits in\n  \
             - home: where a central pile's declarations are\n  \
             - clone: whether a clone would have the pile, which is whether its\n    \
             config is in the last commit\n  \
             - intent: the headline, cut to fit unless --full is given\n  \
             - a line for each finding, problems first, each naming its file, and\n    \
             its line and column where it has them, as :/path:line:column, then\n    \
             what fixes it\n\
             A .pile/ directory that is not a pile is headed (config refused), (not a\n\
             pile) or (unmade).\n\n\
             A problem stops the structure working, and makes doctor exit 1:\n  \
             unreadable-config        the config breaks a rule: correct the line\n  \
             config-not-a-file        the config is a symbolic link: replace it\n  \
             id-claimed-twice         a copied subtree: run pile init in the copy\n  \
             name-claimed-twice       neither pile answers to it: choose again\n  \
             no-intent                nothing says why the pile exists: write it\n  \
             intent-empty             the intent holds nothing: write it\n  \
             intent-unanswered        no headline yet: answer the question init asked\n  \
             intent-comment-unclosed  a <!-- hides the rest: close it with -->\n  \
             intent-not-a-file        the intent is a symbolic link: replace it\n  \
             intent-not-text          the intent is not UTF-8 text: write it again\n  \
             pile-in-pile-directory   a config inside a .pile/ declares nothing: move it\n  \
             pile-directory-is-a-file a .pile that is a file declares nothing: remove it\n  \
             path-claimed-twice       two homes declare one path: keep one\n  \
             key-not-in-layout        a key the pile's layout does not take: remove it\n  \
             path-invalid             a central pile's in-repo-path is no path: write one\n  \
             path-gone                git sees no file under a central pile's in-repo-path\n  \
             path-moved               git moved a central pile's directory: set in-repo-path\n  \
             invalid-name             a central pile's folder is not a name: git mv it\n  \
             file-ignored             git ignores a file of a home it sees: git add -f it\n  \
             central-home-ignored     git ignores a central pile's home: git add -f it\n\
             In a .toml file in a .pile/, each at its line and column where it has\n\
             them, and at the file where it does not:\n  \
             unreadable-declaration   not TOML that reads, so nothing in it is read\n  \
             no-version               does not open with version = \"gitpile/1\": add it\n  \
             unknown-key              a key or header not taken, or one letter from one\n  \
             missing-key              a key the table, or a property's value, needs\n  \
             wrong-value              a key is not what it takes: a name not a word, a\n                           \
             bad reference, a declared property's value not text\n  \
             unknown-type             a type no aux pile creates, or of the wrong sort\n  \
             unknown-value            not one of the declared property's values\n  \
             wrong-on                 a declared property on what its on does not list\n  \
             no-such-name             a link's reference names no node: it says where git\n                           \
             ignores a home that declares the pile, if one does\n  \
             wrong-end                a link's end is of a type its edge type does not allow\n  \
             self-link                a link joins a node to itself\n  \
             declared-twice           written twice, so neither is read: keep one\n  \
             reserved-name            pile as a type or a node; id, name, path, headline in [pile];\n                           \
             a declared property named as a key the format gives,\n                           \
             or one letter from one a table takes\n  \
             types-outside-aux        a type or a property is declared only in an aux pile\n\
             In a diagram, each at its line and column:\n  \
             diagram-invalid          it breaks a rule of its format: fix what it says\n  \
             diagram-no-such-pile     a box's pile:id is the id of no pile\n  \
             diagram-name-differs     a box's pile has another name now: name the box by it\n  \
             diagram-no-such-node     no node of that type and name is at home in that pile\n  \
             diagram-needs-id         a box says its node's type or name, and gives no pile:id\n  \
             diagram-no-such-edge     a line's pile:edge names no link between its two boxes\n  \
             diagram-edge-needs-nodes pile:edge on a line with a box that stands for no node\n  \
             diagram-meta-unknown     a pile: word that pile does not read: it says the nearest\n  \
             diagram-include-invalid  an include's program is refused, or binds no Node or Edge\n  \
             diagram-include-empty    an include finds nothing: correct it, or remove it\n  \
             diagram-misses-node      an include finds a node no box draws: draw it or ignore it\n  \
             diagram-misses-link      an include finds a link no line draws: draw it or ignore it\n  \
             diagram-ignore-no-reason an ignore does not say why: add reason=\n\
             A warning is something to put right that breaks nothing yet. doctor\n\
             still exits 0:\n  \
             no-name                  typed by its path: pile set name gives it one\n  \
             home-ignored             git ignores a .pile/ in a directory it sees files in\n  \
             intent-heading           a heading goes stale when the pile moves: remove it\n  \
             near-property            a key of its own one letter from a declared property's\n                           \
             name: it is still read, and may be meant\n\
             A note is something to know, and breaks nothing:\n  \
             unread-file              a file in a home, or beside them, that pile does not read\n  \
             diagram-ignore-unneeded  an ignore of what a diagram draws, or need not show\n  \
             diagram-hint             a diagram's order makes lines meet: it says a better one\n  \
             not-committed            a clone would not have the pile yet: commit it\n  \
             not-a-pile               a .pile/ with no config: init, or remove it\n  \
             unmade                   the config is gone, and its removal is not committed\n  \
             holds-repository         another repository inside a pile, read by none",
        )
        .override_usage("pile doctor [--full] [--diagrams]")
        .after_help(
            "Examples:\n  \
             pile doctor              every pile, and what is wrong with any of them\n  \
             pile doctor --full       with whole ids and whole headlines\n  \
             pile doctor --diagrams   only the diagrams, and what is wrong with each\n\n\
             Refusals:\n  \
             problems-found           1  the report is printed whole: fix what it lists",
        )
        .arg(no_positional())
        .arg(switch("full", "print whole ids and whole headlines"))
        .arg(switch("diagrams", "check the diagrams and nothing else"))
}

/// The result is `piles`, a row for each .pile/ directory in path order, and
/// `in_no_pile`, the findings no pile is above, and `total`. A row is
/// `name`, `path`, `id`, `kind`, `version` (`null` where there is no config
/// that reads); `layout`, `in-tree` or `central`, and `home`, the folder of
/// its declarations; `is`, which is `pile`, `config refused`, `not a pile` or
/// `unmade`; `parent`, `name`, `path` and `id`, or `null`; `clone`; `intent`,
/// the headline whole, or `null`; and `problems`, `warnings` and `notes`, each
/// a list of findings. A finding is `code`, `file`, `line` and `column`
/// (each `null` where it has none), `message` and `fix`. `total` is `piles`, `declaring_none`,
/// `needing_attention` (the rows with a problem), `problems`, `warnings` and
/// `notes`.
///
/// When there is a problem, the answer refuses as `problems-found`, and the
/// result is still the whole report.
pub(super) fn run(m: &ArgMatches, out: &mut Out) -> Result {
    no_args("doctor", m)?;
    let full = m.get_flag("full");
    let r = open()?;
    let reading = r.read(&State::Working)?;
    let mut s = assemble(
        layout::survey(r.storage(), reading.homes(), LAYOUTS)?,
        &reading.homes().keys,
    );
    // The .toml files of every pile whose config reads: a pile whose config
    // is refused has its own finding already.
    let piles: Vec<Pile> = s.rows.iter().filter_map(Row::pile).collect();
    let (rows, mut declared) = graph::findings(&piles, reading.files());
    named_where_ignored(&r, &mut declared)?;
    s.add(declared);
    // A diagram is held to the graph only when every pile's config reads:
    // a node declared in a pile whose config does not is not in the rows,
    // and would be reported missing by mistake. With no diagram to hold,
    // the graph is not built.
    let homes = reading.homes();
    let kept = reading.files().iter().any(|c| homes.is_diagram(&c.path));
    let declared = (kept.then(|| reading.structure().ok()).flatten())
        .map(|structure| Declared::of_rows(&rows, structure));
    let graph = declared.as_ref().map(Declared::graph);
    if m.get_flag("diagrams") {
        return only_diagrams(out, &s, homes, graph);
    }
    s.add(diagrams::findings_in(homes, graph));
    if s.rows.is_empty() && s.in_no_pile.is_empty() {
        let top = r.top()?;
        putln!(out, "no pile in {}", top.display());
        out.next("pile init", "declares the directory you are in a pile");
        out.next(
            "pile guide adopt",
            "brings piles to a project that declares none, step by step",
        );
        out.result(result(&s));
        return Ok(());
    }
    report(out, &s, full);
    out.result(result(&s));
    if s.failed() {
        let problems = s.count(Severity::Problem);
        return Err(Refusal::new(
            Code::ProblemsFound,
            format!(
                "{} found, so doctor exits 1. Fix what the report lists",
                plural(problems, "problem")
            ),
        )
        .next(
            "pile guide doctor",
            "says what each severity means, and how to work through a report",
        ));
    }
    Ok(())
}

/// Doctor's survey, gathered from what the layout found of each home and
/// the checks of a pile on its own: for each home, the layout's findings
/// of where it is, the files it holds and what a home with no config is,
/// then the pile's own, then whether a clone would have a pile whose
/// config reads. A home the layout says is being unmade is unmade. The
/// rows are gathered, which finds an id or a name
/// claimed twice, and what the layout found among the files in no home
/// joins the pile whose path holds it. A declaration file no home holds
/// is in no pile. What every later stage finds is
/// added after, each to the row of the home that holds its file.
fn assemble(sites: layout::Sites, keys: &Keys) -> Survey {
    let rows = sites
        .homes
        .iter()
        .map(|site| {
            let mut row = doctor::examine_pile(&site.home, keys);
            let mut findings = site.findings.clone();
            // An intent git ignores is there, and is not to be written.
            let intent = site.home.file(INTENT_FILE);
            if (findings.iter()).any(|f| f.code == FILE_IGNORED && f.file == intent) {
                row.findings.retain(|f| f.code != "no-intent");
            }
            findings.append(&mut row.findings);
            row.findings = findings;
            row.committed = site.committed;
            row.findings.extend(site.history(row.is == Is::Pile));
            if site.unmade {
                row.is = Is::Unmade;
            }
            row
        })
        .collect();
    let mut s = doctor::gather(rows);
    s.add_in_subtree(sites.loose);
    // A declaration file no home holds is in no pile: no row holds it.
    s.add(sites.unhomed);
    s
}

/// Says, of each link that names no pile, where a pile of that name is
/// declared in a home git ignores, when one is.
///
/// Only a name nothing answers to is looked for, because the search goes
/// through every ignored directory: it costs nothing where every link finds
/// its pile, and a copy of some project's pile in one is named only when a
/// link asks for its name. A link whose fix already points at a pile git
/// sees, one with no name yet, keeps that fix.
fn named_where_ignored(r: &Repository, findings: &mut [Finding]) -> Result {
    if !findings.iter().any(|f| graph::no_pile_named(f).is_some()) {
        return Ok(());
    }
    let homes = layout::homes(&r.storage().ignored_declarations()?, LAYOUTS);
    for f in findings {
        let Some(name) = graph::no_pile_named(f) else {
            continue;
        };
        // The one nearest the top: a copy is most often deeper.
        let home = (homes.homes.iter())
            .filter(|h| declares(h, name, &homes.keys))
            .min_by_key(|h| h.dir.matches('/').count());
        let Some(home) = home else { continue };
        let config = home.file(CONFIG_FILE);
        let Some(rule) = r.storage().ignored(&[&config])?.pop().flatten() else {
            continue;
        };
        f.fix = format!(
            "a pile of that name is declared in {}, and pile does not see it, because git \
             ignores it by the rule {}. If it is the one meant, have git track it: {}",
            shown(&home.dir),
            Ignored::new(rule, r.storage().working_copy()).by(),
            track(&home.dir)
        );
    }
    Ok(())
}

/// Whether a home declares a pile of this name: the name its layout gives
/// it, or the one its config says.
fn declares(home: &Home, name: &str, keys: &Keys) -> bool {
    let Some(config) = home.get(CONFIG_FILE) else {
        return false;
    };
    match &home.name {
        Some(given) => given == name,
        None => config::parse(&config.bytes, keys).is_ok_and(|c| c.name == name),
    }
}

fn report(out: &mut Out, s: &Survey, full: bool) {
    let id = |id: &str| {
        if full {
            id.to_string()
        } else {
            piles::short(id).to_string()
        }
    };
    let heading_of = |path: &str| -> String {
        match s.find(path).and_then(|r| r.config.as_ref()) {
            Some(cfg) => piles::heading(&cfg.name, path, &id(&cfg.id)),
            None => shown(path),
        }
    };
    for (i, row) in s.rows.iter().enumerate() {
        if i > 0 {
            putln!(out);
        }
        match &row.config {
            // The row's own config: two homes may declare one path.
            Some(cfg) => putln!(
                out,
                "{}  {}/{}",
                piles::heading(&cfg.name, &row.path, &id(&cfg.id)),
                cfg.kind,
                cfg.version
            ),
            None => putln!(out, "{}  ({})", shown(&row.path), row.is.word()),
        }
        if let Some(parent) = &row.parent {
            say(out, "parent", &heading_of(parent));
        }
        // A home in the directory the block is headed by goes without
        // saying, and one apart from it is said.
        if layout_of(row.layout).apart().is_some() {
            say(
                out,
                "home",
                &format!("{}, {}", shown(&row.home), row.layout.name),
            );
        }
        if row.is == Is::Pile {
            let clone = if row.committed {
                "has this pile"
            } else {
                "will not have this pile until its config is committed"
            };
            say(out, "clone", clone);
            if !row.headline.is_empty() {
                say(out, "intent", &clip(&row.headline, full));
            }
        }
        for f in &row.findings {
            say(out, f.severity.word(), &line(f));
        }
        if row.findings.is_empty() {
            say(out, "ok", "nothing to report");
        }
    }
    if !s.in_no_pile.is_empty() {
        if !s.rows.is_empty() {
            putln!(out);
        }
        putln!(out, "in no pile");
        for f in &s.in_no_pile {
            say(out, f.severity.word(), &line(f));
        }
    }
    putln!(out, "\n{}", total(s));
}

/// `doctor --diagrams`: a block for each diagram, and a verdict on them
/// alone.
///
/// The result is `diagrams`, each `name`, `path`, `pile` (`name`, `path`
/// and `id`, or `null` where its `.pile/` is not a pile's), and `problems`
/// and `notes`, each a list of findings; and `total`, which is `diagrams`,
/// `needing_attention`, `problems` and `notes`. When a diagram has a problem, the
/// answer refuses as `problems-found`, and the result is still the whole
/// report.
fn only_diagrams(
    out: &mut Out,
    s: &Survey,
    homes: &piles::Homes,
    graph: Option<diagrams::Graph>,
) -> Result {
    let all = diagrams::found(homes);
    if all.is_empty() {
        putln!(out, "no diagram in any pile");
        out.next(
            "pile guide diagrams",
            "says what a diagram is, and where a pile keeps one",
        );
        out.result(json!({
            "diagrams": [],
            "total": {"diagrams": 0, "needing_attention": 0, "problems": 0, "notes": 0},
        }));
        return Ok(());
    }
    let mut blocks = Vec::new();
    let (mut problems, mut notes, mut ailing) = (0, 0, 0);
    for (i, d) in all.iter().enumerate() {
        if i > 0 {
            putln!(out);
        }
        let findings = diagrams::findings(d, graph);
        let of = |severity: Severity| {
            findings
                .iter()
                .filter(|f| f.severity == severity)
                .collect::<Vec<_>>()
        };
        let (wrong, noted) = (of(Severity::Problem), of(Severity::Note));
        putln!(out, "{}  {}", d.name, shown(&d.path));
        let cfg = s.by_home(&d.home).and_then(|row| row.config.as_ref());
        match cfg {
            Some(cfg) => say(
                out,
                "pile",
                &piles::heading(&cfg.name, &d.covers, piles::short(&cfg.id)),
            ),
            None => say(out, "pile", &format!("{} (not a pile)", shown(&d.covers))),
        }
        for f in &findings {
            say(out, f.severity.word(), &line(f));
        }
        if findings.is_empty() {
            say(out, "ok", "nothing to report");
        }
        if !wrong.is_empty() {
            ailing += 1;
        }
        problems += wrong.len();
        notes += noted.len();
        blocks.push(json!({
            "name": d.name,
            "path": shown(&d.path),
            "pile": cfg.map_or(Value::Null, |c| json!({
                "name": name_of(&c.name),
                "path": shown(&d.covers),
                "id": c.id,
            })),
            "problems": wrong.iter().map(|f| finding(f)).collect::<Vec<_>>(),
            "notes": noted.iter().map(|f| finding(f)).collect::<Vec<_>>(),
        }));
    }
    let count = plural(all.len(), "diagram");
    if problems == 0 && notes == 0 {
        putln!(out, "\n{count}, nothing wrong");
    } else if problems == 0 {
        putln!(out, "\n{count}, nothing wrong: {}", plural(notes, "note"));
    } else {
        putln!(
            out,
            "\n{count}, {ailing} needing attention: {}",
            plural(problems, "problem")
        );
    }
    out.result(json!({
        "diagrams": blocks,
        "total": {
            "diagrams": all.len(),
            "needing_attention": ailing,
            "problems": problems,
            "notes": notes,
        },
    }));
    if problems > 0 {
        return Err(Refusal::new(
            Code::ProblemsFound,
            format!(
                "{} found in the diagrams, so doctor exits 1. Fix what the report lists",
                plural(problems, "problem")
            ),
        )
        .next(
            "pile guide diagrams",
            "says what a diagram may say, and how doctor checks it",
        ));
    }
    Ok(())
}

/// A finding as a line: where it is, what is wrong, and what fixes it.
/// Where it is reads `:/path`, `:/path:line` or `:/path:line:column`, as an
/// editor opens it.
fn line(f: &Finding) -> String {
    let at = match (f.line, f.column) {
        (Some(n), Some(c)) => format!("{}:{n}:{c}", shown(&f.file)),
        (Some(n), None) => format!("{}:{n}", shown(&f.file)),
        _ => shown(&f.file),
    };
    format!("{at}: {}. {}", f.message, capital(&f.fix))
}

/// The fix, starting a sentence. A fix that starts with a command is left as
/// it is typed, because `Pile set name` is not a command anybody can run.
fn capital(s: &str) -> String {
    if s.starts_with("pile ") {
        return s.to_string();
    }
    let mut chars = s.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

fn clip(text: &str, full: bool) -> String {
    if full || text.chars().count() <= HEADLINE {
        return text.to_string();
    }
    let cut: String = text.chars().take(HEADLINE).collect();
    format!("{}…", cut.trim_end())
}

fn total(s: &Survey) -> String {
    let mut out = plural(s.piles(), "pile");
    let none = s.declaring_none();
    if none > 0 {
        // Named as their layout names them, when they are all of one, and
        // as homes when they are of more than one.
        let layouts: Vec<&piles::Words> = s
            .rows
            .iter()
            .filter(|r| !matches!(r.is, Is::Pile | Is::Refused))
            .map(|r| r.layout)
            .collect();
        let what = match layouts.split_first() {
            Some((first, rest)) if rest.iter().all(|l| l == first) => {
                layout_of(first).homes()[usize::from(none != 1)]
            }
            _ => "homes",
        };
        out += &format!(", {none} {what} declaring none");
    }
    let (p, w, n) = (
        s.count(Severity::Problem),
        s.count(Severity::Warning),
        s.count(Severity::Note),
    );
    if p + w + n == 0 {
        return out + ", nothing wrong";
    }
    let mut parts = Vec::new();
    if p > 0 {
        parts.push(plural(p, "problem"));
    }
    if w > 0 {
        parts.push(plural(w, "warning"));
    }
    if n > 0 {
        parts.push(plural(n, "note"));
    }
    if p == 0 {
        format!("{out}, nothing wrong: {}", parts.join(", "))
    } else {
        format!(
            "{out}, {} needing attention: {}",
            s.ailing(),
            parts.join(", ")
        )
    }
}

fn result(s: &Survey) -> Value {
    let rows: Vec<Value> = s.rows.iter().map(|r| row(s, r)).collect();
    json!({
        "piles": rows,
        "in_no_pile": s.in_no_pile.iter().map(finding).collect::<Vec<_>>(),
        "total": {
            "piles": s.piles(),
            "declaring_none": s.declaring_none(),
            "needing_attention": s.ailing(),
            "problems": s.count(Severity::Problem),
            "warnings": s.count(Severity::Warning),
            "notes": s.count(Severity::Note),
        },
    })
}

fn row(s: &Survey, r: &Row) -> Value {
    let mut out = Map::new();
    let cfg = r.config.as_ref();
    out.insert("name".into(), cfg.map_or(Value::Null, |c| name_of(&c.name)));
    out.insert("path".into(), json!(shown(&r.path)));
    out.insert("id".into(), json!(cfg.map(|c| c.id.clone())));
    out.insert("kind".into(), json!(cfg.map(|c| c.kind.clone())));
    out.insert("version".into(), json!(cfg.map(|c| c.version)));
    out.insert("layout".into(), json!(r.layout.name));
    out.insert("home".into(), json!(shown(&r.home)));
    out.insert("is".into(), json!(r.is.word()));
    let parent = r.parent.as_ref().map(|p| {
        let c = s.find(p).and_then(|row| row.config.as_ref());
        json!({
            "name": c.map_or(Value::Null, |c| name_of(&c.name)),
            "path": shown(p),
            "id": c.map(|c| c.id.clone()),
        })
    });
    out.insert("parent".into(), parent.unwrap_or(Value::Null));
    out.insert("clone".into(), json!(r.committed));
    out.insert(
        "intent".into(),
        if r.headline.is_empty() {
            Value::Null
        } else {
            json!(r.headline)
        },
    );
    for (key, severity) in [
        ("problems", Severity::Problem),
        ("warnings", Severity::Warning),
        ("notes", Severity::Note),
    ] {
        let list: Vec<Value> = r
            .findings
            .iter()
            .filter(|f| f.severity == severity)
            .map(finding)
            .collect();
        out.insert(key.into(), Value::Array(list));
    }
    Value::Object(out)
}

fn finding(f: &Finding) -> Value {
    json!({
        "code": f.code,
        "file": shown(&f.file),
        "line": f.line,
        "column": f.column,
        "message": f.message,
        "fix": f.fix,
    })
}
