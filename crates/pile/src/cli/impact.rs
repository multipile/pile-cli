use clap::{ArgMatches, Command};
use serde_json::{Map, Value, json};

use graph::{End, Node, Relations, Sort, Unread, ValueRow};
use piles::changes::{View, arrange};
use piles::{Pile, Structure};
use storage::State;

use super::change::{self, Ends};
use super::status::{entry, line};
use super::{Out, Result, declared, open, pile_value, plural, target};

/// The page that says what a measure is, and how a pile gives its level.
const PROPERTIES: &str = "pile guide properties";

/// What an answer says where there is no level to give.
const UNKNOWN: &str = "unknown";

/// What says why a `[[properties]]` table was not read.
const DOCTOR: &str = "pile doctor";

/// The label of a measure's first line.
const BLAST_RADIUS: &str = "blast radius";

pub(super) fn command() -> Command {
    Command::new("impact")
        .about("A change's blast radius on each measure: the highest level it touches")
        .long_about(format!(
            "Report the blast radius of what changed between two revisions, on each\n\
             measure the repository declares. A measure is a declared property whose\n\
             values are levels, and that a pile may carry: its on lists pile\n\
             ({PROPERTIES}). A change's blast radius on a measure is the\n\
             highest level among the piles it touches.\n\n\
             The revisions are named as pile gitdiff names them:\n{}\n\n\
             The piles the change touches are the ones pile gitdiff lists as changed,\n\
             and each pile the change removes. The measures and their levels are\n\
             those declared at the second side. Each measure is a block, in the\n\
             order of their names, headed by its name and its levels, from least to\n\
             most. Its first line is the blast radius, with what that level means.\n\
             Then comes each touched pile with the level it counts at and what it\n\
             means, highest first. A pile that gives no level on the measure is\n\
             unknown on it, and is listed last. When every touched pile is unknown,\n\
             so is the blast radius. A change in no pile is printed under in no\n\
             pile, as pile gitdiff prints it, and has no level.\n\n\
             A change cannot lower its own blast radius. A pile's level is read at\n\
             both sides: where the change is measured from, and the second side. A\n\
             pile whose level the change rewrote counts at the higher of the two,\n\
             and its line says both. A pile the change removed counts at the level\n\
             it had, and its line says it was removed. A level of the first side\n\
             that is not one of the measure's levels now has no rank: the line\n\
             names it, and it is not counted.\n\n\
             Nor can a change take away the measure it is read by. A measure of the\n\
             first side that is no measure at the second is still answered, as the\n\
             first side declares it, and its block says why first: its table is not\n\
             read at the second side, and pile doctor says why, or the change\n\
             removed it. A pile's level on it is what the pile gives at each side,\n\
             where that is one of the first side's levels. A [[properties]] table\n\
             that is not read at the second side, and was no measure at the first,\n\
             is listed once, under not read: nothing says whether it was meant as\n\
             a measure.\n\n\
             impact starts from each pile on its own, and follows no link. It works\n\
             the blast radius out and judges nothing: a level is what the pile\n\
             declares, nothing checks that it is the right one, and impact exits 0\n\
             whatever the levels are. A repository that wants a gate reads the json.\n\
             pile declares no measure: when neither side declares one and no table\n\
             went unread, impact says so.\n\n\
             In json, measures holds each measure by its name, so the blast radius of\n\
             one is result.measures.<name>.blast_radius: its name, its rank among the\n\
             measure's levels, from 1, and what it means. It is null both when every\n\
             touched pile is unknown and when no pile changed: total.changed and\n\
             total.removed, both 0 only when no pile changed, tell the two apart.\n\
             Each pile has the level it counts at, the level it stood at from and\n\
             to, null where it gave none or was not there, and whether the change\n\
             rewrote its level or removed the pile. A measure's fallback is null, or\n\
             unread or removed when it is answered as the first side declares it.\n\
             unread holds each table under not read: its name, file and line.",
            change::forms("impact")
        ))
        .override_usage(
            "pile impact [<a>] [<b>]\n       pile impact <a>..<b>\n       pile impact <a>...<b>",
        )
        .after_help(format!(
            "Examples:\n  \
             pile impact                                  the working copy, against HEAD\n  \
             pile impact main HEAD                        what HEAD has that main does not\n  \
             pile impact origin/main...HEAD               a pull request into main\n  \
             pile impact main... --format json            the same, for a program to read\n\n\
             Refusals:\n{}",
            change::REFUSALS
        ))
        .arg(change::arg())
}

/// What a pile gave on a measure at one side: the word, and the level
/// that word is among the measure's levels at the second side. A word that
/// is none of them has no level, and so no rank.
struct Stood<'a> {
    name: String,
    level: Option<&'a ValueRow>,
}

/// A pile the change touched, and which side it is read from.
#[derive(Clone, Copy)]
struct Touched<'a> {
    /// As the second side declares it, or the first for one the change
    /// removed.
    pile: &'a Pile,
    /// The change removed it: the second side declares no pile of its id.
    removed: bool,
}

/// A touched pile on one measure.
struct Row<'a> {
    pile: &'a Pile,
    removed: bool,
    /// The first side declares a pile of its id.
    was_there: bool,
    /// What it gave where the change is measured from.
    from: Option<Stood<'a>>,
    /// What it gives at the second side.
    to: Option<Stood<'a>>,
}

impl<'a> Row<'a> {
    /// The level the pile counts at: the higher of the two sides', so a
    /// change that lowers a level, or removes the pile, is still read at
    /// the level the pile had.
    fn level(&self) -> Option<&'a ValueRow> {
        let side = |s: &Option<Stood<'a>>| s.as_ref().and_then(|s| s.level);
        [side(&self.from), side(&self.to)]
            .into_iter()
            .flatten()
            .max_by_key(|l| l.rank)
    }

    /// The change rewrote the level of a pile that both sides declare.
    fn rewritten(&self) -> bool {
        let name = |s: &Option<Stood>| s.as_ref().map(|s| s.name.clone());
        self.was_there && !self.removed && name(&self.from) != name(&self.to)
    }

    /// What the pile's line says of the change, when it rewrote the level
    /// or removed the pile.
    fn clause(&self, measure: &str) -> Option<String> {
        let said = |s: &Option<Stood>| match s {
            None => UNKNOWN.to_string(),
            Some(s) if s.level.is_some() => s.name.clone(),
            Some(s) => format!("{} (no level of {measure})", s.name),
        };
        if self.removed {
            Some(match &self.from {
                Some(s) if s.level.is_none() => {
                    format!("the change removed it, at {}", said(&self.from))
                }
                _ => "the change removed it".to_string(),
            })
        } else if self.rewritten() {
            Some(format!(
                "the change rewrote it from {} to {}",
                said(&self.from),
                said(&self.to)
            ))
        } else {
            None
        }
    }
}

/// A measure, and where each pile the change touched stands on it.
struct Measure<'a> {
    name: &'a str,
    /// Why it is answered as the first side declares it, when it is.
    fallback: Option<Fallback>,
    title: Option<String>,
    /// Its levels, from least to most.
    levels: Vec<&'a ValueRow>,
    /// Each touched pile, by the level it counts at, highest first, and the
    /// piles that count at none last. Piles at one level are in path order.
    piles: Vec<Row<'a>>,
}

impl<'a> Measure<'a> {
    /// The highest level among the touched piles. None when every one is
    /// unknown, or no pile changed.
    fn blast_radius(&self) -> Option<&'a ValueRow> {
        self.piles.first().and_then(Row::level)
    }
}

/// Why a measure is answered as the first side declares it: at the second
/// side it is no measure.
#[derive(Clone, Copy, PartialEq)]
enum Fallback {
    /// Its table has a finding at the second side, so it was not read.
    Unread,
    /// The change removed it, or made it no measure of a pile's.
    Removed,
}

impl Fallback {
    fn word(self) -> &'static str {
        match self {
            Fallback::Unread => "unread",
            Fallback::Removed => "removed",
        }
    }
}

/// The first side of a change, when its piles can be read.
struct First<'a> {
    piles: &'a Structure,
    rows: &'a Relations,
}

/// The names of the measures a state declares: each declared property
/// whose values are levels and whose `on` lists `pile`.
fn declared_measures(rows: &Relations) -> Vec<&str> {
    rows.types
        .iter()
        .filter(|t| t.sort == Sort::Property)
        .filter(|t| {
            rows.type_value(&t.name, graph::KIND)
                .is_some_and(|k| k.to_string() == graph::LEVELS)
        })
        .filter(|t| rows.allowed(&t.name, End::On).contains(&graph::PILE))
        .map(|t| t.name.as_str())
        .collect()
}

/// One measure, with the touched piles. `declares` is the side whose
/// declaration it is answered by, which gives its title and ranks each
/// level: the second side, or the first for a measure the change took away.
fn measure<'a>(
    name: &'a str,
    fallback: Option<Fallback>,
    declares: &'a Relations,
    rows: &'a Relations,
    first: Option<&First<'a>>,
    touched: &[Touched<'a>],
) -> Measure<'a> {
    // A word a side gives, ranked by the levels the measure is answered by.
    let stood = |side: &Relations, p: &Pile| {
        side.value(&Node::Pile(p.id.clone()), name).map(|v| {
            let word = v.to_string();
            Stood {
                level: declares.value_of(name, &word),
                name: word,
            }
        })
    };
    let mut piles: Vec<Row> = touched
        .iter()
        .map(|touched| {
            let p = touched.pile;
            let was_there = first.is_some_and(|f| f.piles.ordered().iter().any(|q| q.id == p.id));
            Row {
                pile: p,
                removed: touched.removed,
                was_there,
                from: first.filter(|_| was_there).and_then(|f| stood(f.rows, p)),
                to: if touched.removed {
                    None
                } else {
                    stood(rows, p)
                },
            }
        })
        .collect();
    // Stable, so piles at one level stay in path order.
    piles.sort_by_key(|row| std::cmp::Reverse(row.level().map(|l| l.rank)));
    Measure {
        name,
        fallback,
        title: declares.type_value(name, "title").map(|v| v.to_string()),
        levels: declares.values_of(name),
        piles,
    }
}

/// The measures a change is answered on, in the order of their names, each
/// with the touched piles: the ones the second side declares, and the ones
/// only the first side declares, which the change took away. `unread` is
/// each `[[properties]]` table the second side did not read.
fn measures<'a>(
    rows: &'a Relations,
    first: Option<&First<'a>>,
    unread: &[Unread],
    touched: &[Touched<'a>],
) -> Vec<Measure<'a>> {
    let now = declared_measures(rows);
    let mut out: Vec<Measure> = now
        .iter()
        .map(|name| measure(name, None, rows, rows, first, touched))
        .collect();
    if let Some(f) = first {
        for name in declared_measures(f.rows) {
            if now.contains(&name) {
                continue;
            }
            let why = if unread.iter().any(|u| u.name.as_deref() == Some(name)) {
                Fallback::Unread
            } else {
                Fallback::Removed
            };
            out.push(measure(name, Some(why), f.rows, rows, first, touched));
        }
    }
    out.sort_by(|a, b| a.name.cmp(b.name));
    out
}

/// The result is `from`, `merge_base` and `to`, as pile gitdiff gives them.
/// Then `measures`, an object that holds each measure by its name, in the
/// order of their names: its `title`, or `null`; its `blast_radius`, the
/// highest level among the touched piles, or `null` when it is unknown; its
/// `levels`, from least to most; and `piles`, each touched pile, highest
/// first. A pile is `name`, `path`, `id`; the `level` it counts at, or
/// `null` when it is unknown; `from` and `to`, the level it stood at where
/// the change is measured from and at the second side, or `null` where it
/// gave none or was not there; `rewritten`, whether the change rewrote its
/// level; and `removed`, whether the change removed the pile. A level is
/// `name`, `rank`, from 1, and `means`. One that is not among the measure's
/// levels has a `rank` and a `means` of `null`. A measure's `fallback` is
/// `null`, or why it is answered as the first side declares it: `unread`,
/// its table has a finding at the second side, or `removed`. Then `unread`,
/// each `[[properties]]` table the second side did not read that was no
/// measure at the first: its `name`, or `null`, its `file` and its `line`.
/// Then `in_no_pile`, the changes in no pile, as pile gitdiff gives them,
/// and `total`: the `piles` there are, how many `changed`, how many the
/// change `removed`, the `measures` answered, the tables `unread`, and the
/// paths `in_no_pile`.
pub(super) fn run(m: &ArgMatches, out: &mut Out) -> Result {
    let named = change::revisions("impact", m)?;
    let r = open()?;
    let storage = r.storage();
    let ends = Ends::read(named, storage)?;
    let reading = r.read(&ends.state())?;
    let s = target::declared(&r, &reading)?;
    let changes = ends.changes(storage)?;
    let view = arrange(s, piles::ROOT, &changes);
    // The first side is read for the levels the piles had. When it cannot
    // be read, or declares no pile, no pile had a level there.
    let before = r.read(&State::At(ends.start().clone())).ok();
    let first = before.as_ref().and_then(|b| {
        Some(First {
            piles: b.structure().ok()?,
            rows: b.relations().ok()?,
        })
    });
    let mut touched: Vec<Touched> = view
        .groups
        .iter()
        .filter(|g| g.changed())
        .map(|g| Touched {
            pile: g.pile,
            removed: false,
        })
        .collect();
    let changed = touched.len();
    if let Some(first) = &first {
        let now = s.ordered();
        for pile in first.piles.ordered() {
            if !now.iter().any(|p| p.id == pile.id) {
                touched.push(Touched {
                    pile,
                    removed: true,
                });
            }
        }
    }
    touched.sort_by(|a, b| a.pile.path.cmp(&b.pile.path));
    let count = Count {
        piles: view.groups.len(),
        changed,
        removed: touched.len() - changed,
    };
    let unread = graph::declarations(&s.ordered(), reading.files()).unread;
    let measures = measures(reading.relations()?, first.as_ref(), &unread, &touched);
    // A table that was a measure at the first side is answered. The others
    // are listed on their own.
    let unread: Vec<Unread> = unread
        .into_iter()
        .filter(|u| {
            !measures
                .iter()
                .any(|m| m.fallback.is_some() && u.name.as_deref() == Some(m.name))
        })
        .collect();
    report(out, &ends, &view, &count, &measures, &unread);
    out.result(result(&ends, &view, &count, &measures, &unread));
    if !unread.is_empty()
        || measures
            .iter()
            .any(|m| m.fallback == Some(Fallback::Unread))
    {
        out.next(DOCTOR, "says why a [[properties]] table is not read");
    } else if measures.is_empty() {
        out.next(PROPERTIES, "says how an aux pile declares a measure");
    }
    if count.touched() > 0 || !view.in_no_pile.is_empty() {
        let typed = ends.typed();
        let gitdiff = if typed.is_empty() {
            "pile gitdiff".to_string()
        } else {
            format!("pile gitdiff {typed}")
        };
        out.next(gitdiff, "lists the paths the change touched, by pile");
    }
    Ok(())
}

/// How many piles the second side declares, how many of them changed, and
/// how many the change removed.
struct Count {
    piles: usize,
    changed: usize,
    removed: usize,
}

impl Count {
    fn touched(&self) -> usize {
        self.changed + self.removed
    }
}

/// A level as a result holds it, or `null` for none.
fn level(l: Option<&ValueRow>) -> Value {
    match l {
        Some(l) => declared::value(&l.value, l.rank, &l.means),
        None => Value::Null,
    }
}

/// What a pile gave at one side, as a result holds it: the level, or the
/// word alone when it is none of the measure's levels, or `null`.
fn stood(s: &Option<Stood>) -> Value {
    match s {
        None => Value::Null,
        Some(Stood { level: Some(l), .. }) => level(Some(l)),
        Some(Stood { name, level: None }) => json!({"name": name, "rank": null, "means": null}),
    }
}

fn result(
    ends: &Ends,
    view: &View,
    count: &Count,
    measures: &[Measure],
    unread: &[Unread],
) -> Value {
    let mut by_name = Map::new();
    for m in measures {
        let piles: Vec<Value> = m
            .piles
            .iter()
            .map(|row| {
                let mut v = pile_value(row.pile);
                v["level"] = level(row.level());
                v["from"] = stood(&row.from);
                v["to"] = stood(&row.to);
                v["rewritten"] = json!(row.rewritten());
                v["removed"] = json!(row.removed);
                v
            })
            .collect();
        by_name.insert(
            m.name.to_string(),
            json!({
                "fallback": m.fallback.map(Fallback::word),
                "title": m.title,
                "blast_radius": level(m.blast_radius()),
                "levels": m.levels.iter().map(|l| level(Some(l))).collect::<Vec<_>>(),
                "piles": piles,
            }),
        );
    }
    let mut out = ends.result();
    out.insert("measures".into(), Value::Object(by_name));
    out.insert(
        "unread".into(),
        unread
            .iter()
            .map(|u| json!({"name": u.name, "file": piles::shown(&u.file), "line": u.line}))
            .collect(),
    );
    out.insert(
        "in_no_pile".into(),
        view.in_no_pile.iter().map(entry).collect(),
    );
    out.insert(
        "total".into(),
        json!({
            "piles": count.piles,
            "changed": count.changed,
            "removed": count.removed,
            "measures": measures.len(),
            "unread": unread.len(),
            "in_no_pile": view.in_no_pile.len(),
        }),
    );
    Value::Object(out)
}

fn report(
    out: &mut Out,
    ends: &Ends,
    view: &View,
    count: &Count,
    measures: &[Measure],
    unread: &[Unread],
) {
    ends.report(out);
    if measures.is_empty() && !unread.is_empty() {
        // Nobody can say that no measure is declared: a table went unread.
    } else if measures.is_empty() {
        putln!(
            out,
            "\nno measure is declared, so the change has no blast radius"
        );
        putln!(
            out,
            "  {PROPERTIES}  says how an aux pile declares a measure"
        );
    } else if count.touched() == 0 {
        putln!(out, "\nno pile changed");
    }
    if count.touched() > 0 {
        for m in measures {
            putln!(out);
            block(out, m);
        }
    }
    if !unread.is_empty() {
        putln!(
            out,
            "\nnot read at the second side: {DOCTOR} says why, and nothing says whether a \
             measure was meant"
        );
        for u in unread {
            let name = u.name.as_deref().unwrap_or("with no name");
            putln!(
                out,
                "   [[properties]] {name}  {}:{}",
                piles::shown(&u.file),
                u.line
            );
        }
    }
    if !view.in_no_pile.is_empty() {
        putln!(out, "\nin no pile");
        for e in &view.in_no_pile {
            line(out, e);
        }
    }
    let mut total = format!(
        "{} of {} changed",
        count.changed,
        plural(count.piles, "pile")
    );
    if count.removed > 0 {
        total += &format!(", {} removed", count.removed);
    }
    if !view.in_no_pile.is_empty() {
        total += &format!(", {} in no pile", plural(view.in_no_pile.len(), "path"));
    }
    putln!(out, "\n{total}");
}

/// One measure: its name, its levels from least to most and its title,
/// then its blast radius, then each touched pile beside the level it counts
/// at, and what the change did to that level.
fn block(out: &mut Out, m: &Measure) {
    let levels: Vec<&str> = m.levels.iter().map(|l| l.value.as_str()).collect();
    put!(out, "{}  {}", m.name, levels.join(" < "));
    match &m.title {
        Some(title) => putln!(out, "  {title}"),
        None => putln!(out),
    }
    match m.fallback {
        Some(Fallback::Unread) => putln!(
            out,
            "   its table is not read at the second side, and {DOCTOR} says why: answered as \
             the first side declares it"
        ),
        Some(Fallback::Removed) => putln!(
            out,
            "   the change removed the measure: answered as the first side declares it"
        ),
        None => {}
    }
    let said = |l: Option<&ValueRow>| l.map_or(UNKNOWN, |l| l.value.as_str()).to_string();
    let width = m
        .piles
        .iter()
        .map(|row| said(row.level()).len())
        .chain([BLAST_RADIUS.len()])
        .max()
        .unwrap_or(0);
    match m.blast_radius() {
        Some(l) => putln!(out, "   {BLAST_RADIUS:<width$}  {}  {}", l.value, l.means),
        None => putln!(
            out,
            "   {BLAST_RADIUS:<width$}  {UNKNOWN}  no pile the change touched gives a level"
        ),
    }
    let headings: Vec<String> = m.piles.iter().map(|row| row.pile.heading()).collect();
    // The widest heading that has a meaning beside it.
    let widest = m
        .piles
        .iter()
        .zip(&headings)
        .filter(|(row, _)| row.level().is_some())
        .map(|(_, h)| h.len())
        .max()
        .unwrap_or(0);
    for (row, heading) in m.piles.iter().zip(&headings) {
        let clause = row.clause(m.name);
        match (row.level(), clause) {
            (Some(l), Some(clause)) => putln!(
                out,
                "   {:<width$}  {heading:<widest$}  {}  ({clause})",
                l.value,
                l.means
            ),
            (Some(l), None) => putln!(
                out,
                "   {:<width$}  {heading:<widest$}  {}",
                l.value,
                l.means
            ),
            (None, Some(clause)) => putln!(out, "   {UNKNOWN:<width$}  {heading}  ({clause})"),
            (None, None) => putln!(out, "   {UNKNOWN:<width$}  {heading}"),
        }
    }
}
