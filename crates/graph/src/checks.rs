//! The checks of what a reader found, and the rows of what passes them. A
//! check reads only the tables a reader hands it, each header, key and
//! value with its line and column, and never a file, so the checks are the
//! same whatever syntax a file is written in.
//!
//! The order is the order each part needs the one before it:
//!
//! 1. the types, from each aux pile's `[[node-types]]` and `[[edge-types]]`;
//! 2. the declared properties, from each aux pile's `[[properties]]`, once
//!    the types each may be written on are known;
//! 3. each pile's own values, from its `[pile]` tables;
//! 4. the nodes, from `[[nodes]]`, each of a node type that exists;
//! 5. the edges, from `[[edges]]`, each of an edge type that exists, between
//!    two nodes its references name.
//!
//! Every table is checked whole, so each mistake in it is a finding, and
//! one mistake never hides another in the same table.
//!
//! One mistake is one finding. A thing written twice is a finding at each
//! place, and neither is read. A type table with any finding does not
//! exist. Either way, the name is remembered as unread ([`Types::unread`],
//! [`Nodes::unread`]), and whatever names it gets no further finding: the
//! one finding already points at what to fix.
//!
//! A key of its own, on a node, an edge or a pile, holds any value, and
//! nothing checks it. The one exception is a key one letter away from a key
//! the table takes, such as `targte`: read as a key of its own, it would
//! leave the link's target out without a word, so it is refused.
//!
//! A key of its own one letter from a declared property's name, where that
//! property may be written, such as `sensitivty`, may be meant, so it is
//! read, and a warning says how near it is.
//!
//! A key named as a declared property is not a key of its own. Where the
//! property says it may be written, what the key gives is held to the
//! property's values, and only a value that is one of them is a row.
//! Anywhere else the key is a finding. A `[[properties]]` table with any
//! finding declares no property, and a key of its name is a key of its own
//! again.

use std::collections::{BTreeMap, BTreeSet};

use piles::config::is_word;
use piles::doctor::{Finding, Severity};
use piles::{Pile, Position, shown};

use crate::Unread;
use crate::toml::{Entry, Header, Raw, RawIs, Table};
use crate::{
    At, Edge, EdgeProp, HEADLINE, ID, Item, KIND, LEVELS, NAME, Node, NodeRow, ONE_OF, PATH, PILE,
    Prop, PropAt, Relations, Sort, TypeOf, TypeProp, Value, ValueRow, finding,
};

/// A table a reader found, and the pile whose `.pile/` it is in, by its
/// place in the piles handed to [`check`].
pub struct Found {
    pub pile: usize,
    pub table: Table,
}

const TITLE: &str = "title";
const DESCRIPTION: &str = "description";
const TYPE: &str = "type";
const SOURCE: &str = "source";
const TARGET: &str = "target";
const DO: &str = "do";
const DONT: &str = "dont";
const ON: &str = "on";
const MEANS: &str = "means";

/// The keys each table takes, besides keys of its own.
const NODE_KEYS: &[&str] = &[TYPE, NAME, TITLE, DESCRIPTION];
const EDGE_KEYS: &[&str] = &[TYPE, SOURCE, TARGET, TITLE, DESCRIPTION];
const PILE_KEYS: &[&str] = &[TITLE, DESCRIPTION];
const NODE_TYPE_KEYS: &[&str] = &[NAME, TITLE, DESCRIPTION];
const EDGE_TYPE_KEYS: &[&str] = &[NAME, TITLE, DESCRIPTION, SOURCE, TARGET, DO, DONT];
const PROPERTY_KEYS: &[&str] = &[NAME, ON, LEVELS, ONE_OF, TITLE, DESCRIPTION];

/// The names no declared property takes: each key the format gives on a
/// node, a link or a pile, and each one `[pile]` never gives.
const KEYS_THE_FORMAT_GIVES: &[&str] = &[
    TYPE,
    NAME,
    SOURCE,
    TARGET,
    TITLE,
    DESCRIPTION,
    ID,
    PATH,
    HEADLINE,
];

/// The keys a node, a link or `[pile]` takes. A key of its own one letter
/// from one of them is refused where it is written, so no declared
/// property is named so either.
const KEYS_A_TABLE_TAKES: &[&str] = &[TYPE, NAME, SOURCE, TARGET, TITLE, DESCRIPTION];

/// How the finding of a link that names no pile starts, before the name.
const NO_PILE_NAMED: &str = "no pile is named @";

/// The fix of such a finding when no pile is known to be the one meant.
const NAME_A_PILE: &str = "name a pile that is named: pile list shows each name";

/// The name a finding says no pile has, when that is what it says and its fix
/// does not say which pile is meant.
pub fn no_pile_named(f: &Finding) -> Option<&str> {
    (f.message.strip_prefix(NO_PILE_NAMED)).filter(|_| f.fix == NAME_A_PILE)
}

struct Ctx<'a> {
    piles: &'a [&'a Pile],
    findings: &'a mut Vec<Finding>,
    rows: &'a mut Relations,
}

impl Ctx<'_> {
    fn say(&mut self, code: &'static str, file: &str, at: Position, message: String, fix: String) {
        self.findings.push(finding(
            code,
            Severity::Problem,
            file,
            Some(at),
            message,
            fix,
        ));
    }

    /// A finding that refuses nothing: what it is about is still read.
    fn warn(&mut self, code: &'static str, file: &str, at: Position, message: String, fix: String) {
        self.findings.push(finding(
            code,
            Severity::Warning,
            file,
            Some(at),
            message,
            fix,
        ));
    }

    fn pile_node(&self, i: usize) -> Node {
        Node::Pile(self.piles[i].id.clone())
    }
}

/// Checks every table found, and adds a row for each thing that passes.
/// What it gives back is each `[[properties]]` table that declares nothing,
/// in the order they were found.
pub fn check(
    piles: &[&Pile],
    found: Vec<Found>,
    findings: &mut Vec<Finding>,
    rows: &mut Relations,
) -> Vec<Unread> {
    let mut cx = Ctx {
        piles,
        findings,
        rows,
    };
    let by = |h: Header| -> Vec<&Found> { found.iter().filter(|f| f.table.header == h).collect() };
    // A property table is read before the types exist, since a type and a
    // declared property may not share a name. What it is on waits for them.
    let declaring: Vec<Declaring> = by(Header::Property)
        .into_iter()
        .filter_map(|f| property_table(&mut cx, f))
        .collect();
    let types = types(
        &mut cx,
        &by(Header::NodeType),
        &by(Header::EdgeType),
        &declaring,
    );
    let properties = properties(&mut cx, &declaring, &types);
    pile_values(&mut cx, &by(Header::Pile), &properties);
    let nodes = nodes(&mut cx, &by(Header::Node), &types, &properties);
    edges(&mut cx, &by(Header::Edge), &types, &nodes, &properties);
    by(Header::Property)
        .into_iter()
        .map(|f| unread(&f.table))
        .filter(|u| {
            u.name
                .as_ref()
                .is_none_or(|name| !properties.exist.contains_key(name))
        })
        .collect()
}

/// A `[[properties]]` table as one that declares nothing: its name, when it
/// gives one as text, and where the table starts.
pub(crate) fn unread(t: &Table) -> Unread {
    Unread {
        name: t
            .get(NAME)
            .and_then(|e| e.value.text())
            .filter(|name| !name.is_empty())
            .map(str::to_string),
        file: t.file.clone(),
        line: t.at.line,
    }
}

// ---------------------------------------------------------------- values

/// The values a raw value is, as rows hold them: one for a single value, one
/// for each single value in a list, each once, and none for a table.
fn values(raw: &Raw) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let all: Vec<Value> = match &raw.is {
        RawIs::List(items) => items.iter().filter_map(single).collect(),
        _ => single(raw).into_iter().collect(),
    };
    for v in all {
        if !out.contains(&v) {
            out.push(v);
        }
    }
    out
}

fn single(raw: &Raw) -> Option<Value> {
    Some(match &raw.is {
        RawIs::Text(s) | RawIs::Datetime(s) => Value::Text(s.clone()),
        RawIs::Integer(n) => Value::Integer(*n),
        RawIs::Float(s) => Value::Float(s.clone()),
        RawIs::Boolean(b) => Value::Boolean(*b),
        RawIs::List(_) | RawIs::Table(_) => return None,
    })
}

/// A key the format gives as text, such as a title. None, with a finding,
/// when it is not text.
fn text(cx: &mut Ctx, file: &str, e: &Entry) -> Option<String> {
    match e.value.text() {
        Some(s) => Some(s.to_string()),
        None => {
            cx.say(
                "wrong-value",
                file,
                e.value.at,
                format!("{} is {}, and it is text", e.key.word, e.value.what()),
                format!("write {} between double quotes", e.key.word),
            );
            None
        }
    }
}

/// A key the format gives as a word, such as a name.
fn word(cx: &mut Ctx, file: &str, e: &Entry) -> Option<String> {
    let s = text(cx, file, e)?;
    if is_word(&s) {
        return Some(s);
    }
    cx.say(
        "wrong-value",
        file,
        e.value.at,
        format!(
            "{} is {s:?}, and it is a word: lowercase letters, digits and hyphens, starting with \
             a letter",
            e.key.word
        ),
        format!("write {} as a word", e.key.word),
    );
    None
}

fn missing(cx: &mut Ctx, t: &Table, key: &str, why: &str) {
    cx.say(
        "missing-key",
        &t.file,
        t.at,
        format!(
            "this {} table gives no {key}, and {why}",
            t.header.written()
        ),
        format!("give it {key}"),
    );
}

/// Whether two keys are one edit apart: one letter added, removed, changed,
/// or two side by side swapped.
fn one_apart(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a == b || a.len().abs_diff(b.len()) > 1 {
        return false;
    }
    let (n, m) = (a.len(), b.len());
    let mut d = vec![vec![0usize; m + 1]; n + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=n {
        for j in 1..=m {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            d[i][j] = (d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1)
                .min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    d[n][m] == 1
}

/// The entries of a node, a link or `[pile]` that become rows: its `title`
/// and `description` when each is text, and each key of its own that is a
/// word and not one letter from a key the table takes. Each other entry is
/// a finding. The keys in `skip`, which the caller reads itself, such as
/// `type`, are skipped. `takes` is every key the table takes.
fn row_entries<'t>(cx: &mut Ctx, t: &'t Table, skip: &[&str], takes: &[&str]) -> Vec<&'t Entry> {
    let mut out = Vec::new();
    for e in &t.entries {
        let key = e.key.word.as_str();
        if key == TITLE || key == DESCRIPTION {
            if text(cx, &t.file, e).is_some() {
                out.push(e);
            }
            continue;
        }
        if skip.contains(&key) {
            continue;
        }
        if !is_word(key) {
            cx.say(
                "unknown-key",
                &t.file,
                e.key.at,
                format!(
                    "{key:?} is not a key the table takes, and a key of its own is a word: \
                     lowercase letters, digits and hyphens, starting with a letter"
                ),
                "rename the key to a word".to_string(),
            );
            continue;
        }
        if let Some(meant) = takes.iter().find(|k| one_apart(key, k)) {
            cx.say(
                "unknown-key",
                &t.file,
                e.key.at,
                format!(
                    "{key} is one letter from {meant}, which {} takes, so it is read as a \
                     mistake and not as a key of its own",
                    t.header.written()
                ),
                format!("write {meant}, or give the key of its own a name further from it"),
            );
            continue;
        }
        out.push(e);
    }
    out
}

/// Adds the rows of what one key of a node or an edge gives: a row for each
/// value, and one of where it is written.
///
/// This is where a key is read, so it is where the warning of a key one
/// letter from a declared property's name is said.
fn add_values(cx: &mut Ctx, item: &Item, file: &str, given: &Given) {
    if let Some((message, fix)) = &given.near {
        cx.warn(
            "near-property",
            file,
            given.entry.key.at,
            message.clone(),
            fix.clone(),
        );
    }
    let rows = &mut *cx.rows;
    let (key, raw) = (given.entry.key.word.as_str(), &given.entry.value);
    let Some(vs) = given.values.clone() else {
        return;
    };
    if vs.is_empty() {
        return;
    }
    for value in vs {
        match item {
            Item::Node(node) => rows.prop.push(Prop {
                node: node.clone(),
                property: key.to_string(),
                value,
            }),
            Item::Edge(edge) => rows.edge_prop.push(EdgeProp {
                edge: edge.clone(),
                property: key.to_string(),
                value,
            }),
            Item::Type(name) => rows.type_prop.push(TypeProp {
                of_type: name.clone(),
                property: key.to_string(),
                value,
            }),
        }
    }
    rows.prop_at.push(PropAt {
        item: item.clone(),
        property: key.to_string(),
        file: shown(file),
        at: raw.at,
    });
}

/// Where each place is written, for a finding that names the others.
fn places(of: &[(&str, Position)]) -> String {
    of.iter()
        .map(|(file, at)| format!("{}:{}:{}", shown(file), at.line, at.column))
        .collect::<Vec<_>>()
        .join(", ")
}

/// A finding at each of the places one thing is written, when it is written
/// more than once.
fn twice(cx: &mut Ctx, what: &str, written: &[(&str, Position)]) {
    for (i, (file, at)) in written.iter().enumerate() {
        let others: Vec<(&str, Position)> = written
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(_, w)| *w)
            .collect();
        cx.say(
            "declared-twice",
            file,
            *at,
            format!(
                "{what} is written here and at {}, and each thing is written once, so neither is \
                 read",
                places(&others)
            ),
            "remove all but one".to_string(),
        );
    }
}

// ---------------------------------------------------------------- types

/// A type while it is checked: what its table says, before it is rows.
#[derive(Debug, Clone)]
pub(crate) struct TypeRow {
    pub name: String,
    pub edge: bool,
    /// The aux pile whose `.pile/` creates it.
    pub home: Node,
    /// Its table: the file, from the top, and where the table starts.
    pub file: String,
    pub at: Position,
    /// Its `title`, `description`, `do` and `dont`, each where it is written.
    pub props: Vec<(&'static str, String, Position)>,
    /// The node types an edge type's source may be, and its target.
    pub source: Vec<String>,
    pub target: Vec<String>,
}

/// The types that exist, by name, and the names of those that are written
/// but not read: written twice, or with a finding in their table.
pub(crate) struct Types {
    pub exist: BTreeMap<String, TypeRow>,
    pub unread: BTreeSet<String>,
}

impl Types {
    fn node_type(&self, name: &str) -> bool {
        name == PILE || self.exist.get(name).is_some_and(|t| !t.edge)
    }
}

/// One type table, read: its row, where its name is, its ends as written,
/// and whether the table had a finding.
struct Candidate<'f> {
    row: TypeRow,
    name_at: Position,
    ends: Vec<(&'static str, Vec<(String, Position)>)>,
    found: &'f Found,
    clean: bool,
}

fn types(
    cx: &mut Ctx,
    node_types: &[&Found],
    edge_types: &[&Found],
    declaring: &[Declaring],
) -> Types {
    let mut candidates: Vec<Candidate> = Vec::new();
    for f in node_types.iter().chain(edge_types) {
        if let Some(c) = type_table(cx, f) {
            candidates.push(c);
        }
    }

    // A name written in two tables is two, whether either table is clean.
    // A type and a declared property share no name either, so the property
    // tables count here, and a name written twice is neither's.
    let mut written: BTreeMap<&str, Vec<(&str, Position)>> = BTreeMap::new();
    for c in &candidates {
        let place = (c.found.table.file.as_str(), c.name_at);
        written.entry(&c.row.name).or_default().push(place);
    }
    for d in declaring {
        let place = (d.found.table.file.as_str(), d.name_at);
        written.entry(&d.name).or_default().push(place);
    }
    let mut unread = BTreeSet::new();
    for (name, places) in &written {
        if places.len() < 2 {
            continue;
        }
        let types = candidates.iter().filter(|c| c.row.name == *name).count();
        let what = if types == places.len() {
            format!("the type {name}")
        } else if types == 0 {
            format!("the declared property {name}")
        } else {
            format!("the name {name}, of a type and of a declared property,")
        };
        twice(cx, &what, places);
        unread.insert(name.to_string());
    }
    let mut exist: BTreeMap<String, TypeRow> = BTreeMap::new();
    for c in &candidates {
        if unread.contains(&c.row.name) {
            continue;
        }
        if c.clean {
            exist.insert(c.row.name.clone(), c.row.clone());
        } else {
            unread.insert(c.row.name.clone());
        }
    }

    // An edge type's ends name node types, which are all known by now. An
    // end that names none is a finding in the edge type's table, so the edge
    // type does not exist either.
    for c in &candidates {
        if !exist.get(&c.row.name).is_some_and(|t| t.edge) {
            continue;
        }
        let mut clean = true;
        let mut lists: Vec<(&str, Vec<String>)> = Vec::new();
        for (key, list) in &c.ends {
            for (end, at) in list {
                if end == PILE || exist.get(end).is_some_and(|t| !t.edge) {
                    continue;
                }
                clean = false;
                if unread.contains(end) {
                    continue;
                }
                let why = if exist.contains_key(end) {
                    format!("{end} is an edge type, and {key} names node types")
                } else {
                    format!("{key} names {end}, and no aux pile creates a node type of that name")
                };
                cx.say(
                    "unknown-type",
                    &c.found.table.file,
                    *at,
                    why,
                    format!(
                        "name a node type an aux pile creates, or pile, or create {end} \
                         (pile guide types)"
                    ),
                );
            }
            lists.push((key, list.iter().map(|(n, _)| n.clone()).collect()));
        }
        if !clean {
            exist.remove(&c.row.name);
            unread.insert(c.row.name.clone());
            continue;
        }
        let row = exist.get_mut(&c.row.name).expect("the edge type exists");
        for (key, list) in lists {
            if key == SOURCE {
                row.source = list;
            } else {
                row.target = list;
            }
        }
    }
    for t in exist.values() {
        type_rows(cx.rows, t);
    }
    Types { exist, unread }
}

/// The rows of a type that exists: `type`, `type_prop` and `allows`, with
/// where its table and each value are written.
fn type_rows(rows: &mut Relations, t: &TypeRow) {
    rows.types.push(TypeOf {
        name: t.name.clone(),
        sort: if t.edge { Sort::Edge } else { Sort::Node },
        home: t.home.clone(),
    });
    let item = Item::Type(t.name.clone());
    rows.at.push(At {
        item: item.clone(),
        file: shown(&t.file),
        at: t.at,
    });
    for (property, value, at) in &t.props {
        rows.type_prop.push(TypeProp {
            of_type: t.name.clone(),
            property: property.to_string(),
            value: Value::Text(value.clone()),
        });
        rows.prop_at.push(PropAt {
            item: item.clone(),
            property: property.to_string(),
            file: shown(&t.file),
            at: *at,
        });
    }
    for (end, list) in [
        (crate::End::Source, &t.source),
        (crate::End::Target, &t.target),
    ] {
        for node_type in list {
            rows.allows.push(crate::Allows {
                edge_type: t.name.clone(),
                end,
                node_type: node_type.clone(),
            });
        }
    }
}

/// Reads one type table. None when it has no name to remember it by; a
/// finding says why. A candidate that is not clean had a finding, and does
/// not exist.
fn type_table<'f>(cx: &mut Ctx, f: &'f Found) -> Option<Candidate<'f>> {
    let t = &f.table;
    let before = cx.findings.len();
    let edge = t.header == Header::EdgeType;
    let takes = if edge { EDGE_TYPE_KEYS } else { NODE_TYPE_KEYS };
    let mut row = TypeRow {
        name: String::new(),
        edge,
        home: cx.pile_node(f.pile),
        file: t.file.clone(),
        at: t.at,
        props: Vec::new(),
        source: Vec::new(),
        target: Vec::new(),
    };
    let mut name_at = t.at;
    let mut ends = Vec::new();
    for e in &t.entries {
        let key = e.key.word.as_str();
        if !takes.contains(&key) {
            cx.say(
                "unknown-key",
                &t.file,
                e.key.at,
                format!(
                    "{key} is not a key of {}, which takes {}",
                    t.header.written(),
                    takes.join(", ")
                ),
                "remove the key: a type says nothing of the keys its nodes or links carry of \
                 their own"
                    .to_string(),
            );
            continue;
        }
        match key {
            NAME => {
                name_at = e.value.at;
                // The name as written is remembered even when it is not a
                // word, so that a node of it is no further finding.
                row.name = e.value.text().unwrap_or_default().to_string();
                word(cx, &t.file, e);
            }
            TITLE | DESCRIPTION | DO | DONT => {
                if let Some(value) = text(cx, &t.file, e) {
                    let property = takes.iter().find(|k| **k == key).expect("a key it takes");
                    row.props.push((property, value, e.value.at));
                }
            }
            _ => {
                let fix = format!("write {key} = [\"pile\"], or the node types it allows");
                let holds = "a list of node types, each by its name";
                if let Some(list) = word_list(cx, &t.file, e, holds, &fix) {
                    ends.push((if key == SOURCE { SOURCE } else { TARGET }, list));
                }
            }
        }
    }
    if edge {
        for key in [SOURCE, TARGET] {
            if t.get(key).is_none() {
                missing(
                    cx,
                    t,
                    key,
                    "an edge type says which node types each end may be",
                );
            }
        }
    }
    if t.get(NAME).is_none() {
        missing(cx, t, NAME, "a type is named by its name");
        return None;
    }
    if row.name == PILE {
        cx.say(
            "reserved-name",
            &t.file,
            name_at,
            "pile is the type of every pile, and the format creates it, so no aux pile does"
                .to_string(),
            "give the type another name".to_string(),
        );
        return None;
    }
    if row.name.is_empty() {
        return None;
    }
    Some(Candidate {
        row,
        name_at,
        ends,
        found: f,
        clean: cx.findings.len() == before,
    })
}

/// An edge type's `source` or `target`, or a declared property's `on`: a
/// list of words, each where it is written. `holds` says what the list
/// holds, for the finding of one that is not such a list.
fn word_list(
    cx: &mut Ctx,
    file: &str,
    e: &Entry,
    holds: &str,
    fix: &str,
) -> Option<Vec<(String, Position)>> {
    let bad = |cx: &mut Ctx, at: Position, what: String| {
        cx.say(
            "wrong-value",
            file,
            at,
            format!("{} is {what}, and it is {holds}", e.key.word),
            fix.to_string(),
        );
    };
    let RawIs::List(items) = &e.value.is else {
        bad(cx, e.value.at, e.value.what());
        return None;
    };
    let mut out = Vec::new();
    for item in items {
        match item.text().filter(|s| is_word(s)) {
            Some(s) => out.push((s.to_string(), item.at)),
            None => {
                bad(cx, item.at, format!("a list that holds {}", item.what()));
                return None;
            }
        }
    }
    Some(out)
}

// ---------------------------------------------------- declared properties

/// A declared property that exists: whether its values are levels, what it
/// may be written on, and the values it may take.
pub(crate) struct Property {
    pub levels: bool,
    pub on: Vec<String>,
    pub values: Vec<String>,
}

/// The declared properties that exist, by name. One whose table has a
/// finding is not among them, and a key of its name is a key of its own.
pub(crate) struct Properties {
    pub exist: BTreeMap<String, Property>,
}

/// One `[[properties]]` table, read: what it says, before it is rows, and
/// whether the table had a finding.
struct Declaring<'f> {
    name: String,
    name_at: Position,
    found: &'f Found,
    /// Whether `levels` gave its values, and not `one-of`.
    levels: bool,
    /// What it may be written on, each name where it is written.
    on: Vec<(String, Position)>,
    /// Its values in the order they are written, each with what it means.
    values: Vec<(String, String)>,
    /// Its `title` and `description`, each where it is written.
    props: Vec<(&'static str, String, Position)>,
    clean: bool,
}

/// Reads one `[[properties]]` table. None when it has no name to remember
/// it by, or a name the format keeps; a finding says why.
fn property_table<'f>(cx: &mut Ctx, f: &'f Found) -> Option<Declaring<'f>> {
    let t = &f.table;
    let before = cx.findings.len();
    let mut d = Declaring {
        name: String::new(),
        name_at: t.at,
        found: f,
        levels: false,
        on: Vec::new(),
        values: Vec::new(),
        props: Vec::new(),
        clean: false,
    };
    let mut lists: Vec<&Entry> = Vec::new();
    for e in &t.entries {
        match e.key.word.as_str() {
            NAME => {
                d.name_at = e.value.at;
                d.name = e.value.text().unwrap_or_default().to_string();
                word(cx, &t.file, e);
            }
            key @ (TITLE | DESCRIPTION) => {
                if let Some(value) = text(cx, &t.file, e) {
                    let property = if key == TITLE { TITLE } else { DESCRIPTION };
                    d.props.push((property, value, e.value.at));
                }
            }
            ON => {
                let holds = "a list of what may carry the property: pile, node types and edge \
                             types, each by its name";
                let fix = "write on = [\"pile\"], or the types whose nodes or links carry it";
                match word_list(cx, &t.file, e, holds, fix) {
                    // On nothing, no key of its name could ever be held
                    // to it.
                    Some(list) if list.is_empty() => cx.say(
                        "wrong-value",
                        &t.file,
                        e.value.at,
                        "on is an empty list, and a declared property is on at least one \
                         thing: pile, a node type or an edge type"
                            .to_string(),
                        fix.to_string(),
                    ),
                    Some(list) => d.on = list,
                    None => {}
                }
            }
            LEVELS | ONE_OF => lists.push(e),
            key => cx.say(
                "unknown-key",
                &t.file,
                e.key.at,
                format!(
                    "{key} is not a key of {}, which takes {}",
                    t.header.written(),
                    PROPERTY_KEYS.join(", ")
                ),
                "remove the key: a declared property says its values and what may carry it, \
                 and nothing else of them"
                    .to_string(),
            ),
        }
    }
    lists.sort_by_key(|e| e.key.at);
    for e in &lists {
        d.levels = e.key.word == LEVELS;
        d.values = value_list(cx, &t.file, e);
    }
    let refused = |key: &str| t.refused.iter().any(|k| k == key);
    match lists.as_slice() {
        [_] => {}
        // A levels or one-of the reader refused has its finding already.
        [] if refused(LEVELS) || refused(ONE_OF) => {}
        [] => cx.say(
            "wrong-value",
            &t.file,
            t.at,
            format!(
                "this {} table gives neither levels nor one-of, and a declared property says \
                 the values it may take",
                t.header.written()
            ),
            "give it levels, written from least to most, or one-of when its values have no \
             order (pile guide properties)"
                .to_string(),
        ),
        [_, second, ..] => cx.say(
            "wrong-value",
            &t.file,
            second.value.at,
            "the table gives both levels and one-of, and a declared property's values are one \
             or the other"
                .to_string(),
            "keep levels when the values are in order, and one-of when they are not".to_string(),
        ),
    }
    if t.get(ON).is_none() && !refused(ON) {
        missing(cx, t, ON, "a declared property says what may carry it");
    }
    if t.get(NAME).is_none() {
        if !refused(NAME) {
            missing(cx, t, NAME, "a declared property is named by its name");
        }
        return None;
    }
    if d.name == PILE || KEYS_THE_FORMAT_GIVES.contains(&d.name.as_str()) {
        let why = if d.name == PILE {
            "pile is the type of every pile, and a declared property shares no name with a type"
                .to_string()
        } else {
            format!(
                "{} is a key the format gives, so no declared property takes its name",
                d.name
            )
        };
        cx.say(
            "reserved-name",
            &t.file,
            d.name_at,
            why,
            "give the declared property another name".to_string(),
        );
        return None;
    }
    if d.name.is_empty() {
        return None;
    }
    // Wherever it were written, the one-letter rule would refuse it as the
    // key misspelled, so it could never be given.
    if let Some(key) = KEYS_A_TABLE_TAKES.iter().find(|k| one_apart(&d.name, k)) {
        cx.say(
            "reserved-name",
            &t.file,
            d.name_at,
            format!(
                "{} is one letter from {key}, a key the format gives, so where it is written \
                 it could not be told from {key} misspelled",
                d.name
            ),
            format!("give the declared property a name further from {key}"),
        );
        return None;
    }
    // A key the reader refused is a finding in this table too.
    d.clean = cx.findings.len() == before && t.refused.is_empty();
    Some(d)
}

/// A declared property's `levels` or `one-of`: a list of inline tables, at
/// least one, each a value's `name` and what it `means`. The values that
/// read are returned in the order they are written. Each thing that does
/// not read is a finding.
fn value_list(cx: &mut Ctx, file: &str, e: &Entry) -> Vec<(String, String)> {
    let key = e.key.word.as_str();
    let fix = format!("write {key} = [{{ name = \"a-word\", means = \"what it means\" }}]");
    let RawIs::List(items) = &e.value.is else {
        cx.say(
            "wrong-value",
            file,
            e.value.at,
            format!(
                "{key} is {}, and it is a list of values, each an inline table with name and \
                 means",
                e.value.what()
            ),
            fix,
        );
        return Vec::new();
    };
    if items.is_empty() {
        cx.say(
            "wrong-value",
            file,
            e.value.at,
            format!("{key} is an empty list, and a declared property takes at least one value"),
            fix,
        );
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut named: BTreeMap<String, Vec<(&str, Position)>> = BTreeMap::new();
    for item in items {
        let RawIs::Table(entries) = &item.is else {
            cx.say(
                "wrong-value",
                file,
                item.at,
                format!(
                    "{key} holds {}, and each value is an inline table with name and means",
                    item.what()
                ),
                fix.clone(),
            );
            // A list written as words is one mistake, said once.
            break;
        };
        let (mut name, mut means) = (None, None);
        for v in entries {
            match v.key.word.as_str() {
                NAME => name = word(cx, file, v).map(|w| (w, v.value.at)),
                MEANS => means = text(cx, file, v),
                other => cx.say(
                    "unknown-key",
                    file,
                    v.key.at,
                    format!("{other} is not a key of a value, which takes name and means"),
                    "remove the key".to_string(),
                ),
            }
        }
        for (required, why) in [
            (NAME, "a value is named by a word"),
            (MEANS, "a value says what it means"),
        ] {
            if !entries.iter().any(|v| v.key.word == required) {
                cx.say(
                    "missing-key",
                    file,
                    item.at,
                    format!("this value of {key} gives no {required}, and {why}"),
                    format!("give it {required}"),
                );
            }
        }
        if let (Some((name, at)), Some(means)) = (name, means) {
            named.entry(name.clone()).or_default().push((file, at));
            out.push((name, means));
        }
    }
    for (name, places) in &named {
        if places.len() > 1 {
            twice(cx, &format!("the value {name}"), places);
        }
    }
    out
}

/// The declared properties that exist, once the types each may be written
/// on are known, and the rows of each: `type`, `type_prop`, `allows` and
/// `value`, with where its table and each value are written.
fn properties(cx: &mut Ctx, declaring: &[Declaring], types: &Types) -> Properties {
    let mut exist = BTreeMap::new();
    for d in declaring {
        // A name written twice is no property, and has its findings.
        if types.unread.contains(&d.name) {
            continue;
        }
        let t = &d.found.table;
        let mut clean = d.clean;
        for (on, at) in &d.on {
            if on == PILE || types.exist.contains_key(on) {
                continue;
            }
            clean = false;
            if types.unread.contains(on) {
                continue;
            }
            cx.say(
                "unknown-type",
                &t.file,
                *at,
                format!("on names {on}, which is neither pile nor a type an aux pile creates"),
                format!(
                    "name pile, a node type or an edge type, or create {on} (pile guide types)"
                ),
            );
        }
        if !clean {
            continue;
        }
        let mut on: Vec<String> = d.on.iter().map(|(name, _)| name.clone()).collect();
        on.sort();
        on.dedup();
        property_rows(cx, d, &on);
        exist.insert(
            d.name.clone(),
            Property {
                levels: d.levels,
                on,
                values: d.values.iter().map(|(name, _)| name.clone()).collect(),
            },
        );
    }
    Properties { exist }
}

fn property_rows(cx: &mut Ctx, d: &Declaring, on: &[String]) {
    let t = &d.found.table;
    let rows = &mut *cx.rows;
    rows.types.push(TypeOf {
        name: d.name.clone(),
        sort: Sort::Property,
        home: Node::Pile(cx.piles[d.found.pile].id.clone()),
    });
    let item = Item::Type(d.name.clone());
    rows.at.push(At {
        item: item.clone(),
        file: shown(&t.file),
        at: t.at,
    });
    for (property, value, at) in &d.props {
        rows.type_prop.push(TypeProp {
            of_type: d.name.clone(),
            property: property.to_string(),
            value: Value::Text(value.clone()),
        });
        rows.prop_at.push(PropAt {
            item: item.clone(),
            property: property.to_string(),
            file: shown(&t.file),
            at: *at,
        });
    }
    rows.type_prop.push(TypeProp {
        of_type: d.name.clone(),
        property: KIND.to_string(),
        value: Value::Text(if d.levels { LEVELS } else { ONE_OF }.to_string()),
    });
    for name in on {
        rows.allows.push(crate::Allows {
            edge_type: d.name.clone(),
            end: crate::End::On,
            node_type: name.clone(),
        });
    }
    for (i, (value, means)) in d.values.iter().enumerate() {
        rows.value.push(ValueRow {
            property: d.name.clone(),
            rank: i + 1,
            value: value.clone(),
            means: means.clone(),
        });
    }
}

/// What one key of a node, a link or `[pile]` gives, once it is held to the
/// declared property of its name, when there is one.
struct Given<'t> {
    entry: &'t Entry,
    /// The values that become rows. None when the key is refused, with a
    /// finding: it is still written, so a second one is still a second.
    values: Option<Vec<Value>>,
    /// The warning that the key is one letter from a declared property's
    /// name, as its message and its fix. It is said only once the key is
    /// read, since it says the key is.
    near: Option<(String, String)>,
}

/// Holds each entry that would be a row to the declared property of its
/// name. `on` is what the table is: `pile`, or the type of its node or its
/// link. With none, the type is not known, and nothing is held.
///
/// A key no property is named as is a key of its own, with whatever it
/// gives. A key named as a declared property is that property where its
/// `on` lists what the table is, and a finding anywhere else.
fn given<'t>(
    cx: &mut Ctx,
    properties: &Properties,
    t: &'t Table,
    entries: Vec<&'t Entry>,
    on: Option<&str>,
) -> Vec<Given<'t>> {
    let mut out = Vec::new();
    for entry in entries {
        let key = entry.key.word.as_str();
        let mut near = None;
        let declared = on.and_then(|on| properties.exist.get(key).map(|p| (on, p)));
        let this = |on: &str| match t.header {
            Header::Node => format!("a node of type {on}"),
            Header::Edge => format!("a link of type {on}"),
            _ => "a pile".to_string(),
        };
        let values = match declared {
            None => {
                if let Some(on) = on {
                    near = near_property(properties, entry, on, &this(on));
                }
                Some(values(&entry.value))
            }
            Some((on, p)) if p.on.iter().any(|o| o == on) => {
                Some(declared_values(cx, &t.file, entry, p))
            }
            Some((on, p)) => {
                let this = this(on);
                cx.say(
                    "wrong-on",
                    &t.file,
                    entry.key.at,
                    format!(
                        "{key} is a declared property on {}, and this is {this}, so nothing \
                         would check it here",
                        listed(&p.on, "and")
                    ),
                    format!(
                        "remove the key, or add {on} to the on of {key} where it is declared \
                         (pile guide properties)"
                    ),
                );
                None
            }
        };
        out.push(Given {
            entry,
            values,
            near,
        });
    }
    out
}

/// The warning of a key of its own that is one letter from the name of a
/// declared property that may be written here, as its message and its fix.
/// The key may be meant, so it is read all the same, and the warning says
/// both ways out. No property is named one letter from a key the format
/// gives, so such a key, a `title` say, is never warned of.
fn near_property(
    properties: &Properties,
    entry: &Entry,
    on: &str,
    this: &str,
) -> Option<(String, String)> {
    let key = entry.key.word.as_str();
    let (meant, _) = properties
        .exist
        .iter()
        .find(|(name, p)| one_apart(key, name) && p.on.iter().any(|o| o == on))?;
    Some((
        format!(
            "{key} is one letter from {meant}, a declared property on {this}. It is read as a \
             key of its own, so nothing holds what it gives to the values of {meant}"
        ),
        format!(
            "if {meant} is meant, rename the key to it. If {key} is a key of its own, leave \
             it as it is"
        ),
    ))
}

/// Words as a sentence lists them: `low, medium and high`.
fn listed(words: &[String], last: &str) -> String {
    match words {
        [] => "nothing".to_string(),
        [one] => one.clone(),
        [rest @ .., end] => format!("{} {last} {end}", rest.join(", ")),
    }
}

/// What a key gives for a declared property: each value that is one of the
/// property's values. Text is one value, and a list is several, of a one-of
/// property only. Anything else is a finding, at the value or the item.
fn declared_values(cx: &mut Ctx, file: &str, e: &Entry, p: &Property) -> Vec<Value> {
    let key = e.key.word.as_str();
    let what = if p.levels { "levels" } else { "values" };
    let takes = listed(&p.values, "and");
    let one = |cx: &mut Ctx, raw: &Raw, item: bool| -> Option<Value> {
        let Some(s) = raw.text() else {
            let (holds, form) = if item {
                ("holds", "each item is text")
            } else if p.levels {
                ("is", "it is text")
            } else {
                ("is", "it is text, or a list of text")
            };
            cx.say(
                "wrong-value",
                file,
                raw.at,
                format!(
                    "{key} {holds} {}, and {form}: its {what} are {takes}",
                    raw.what()
                ),
                format!("write one of its {what} between double quotes"),
            );
            return None;
        };
        if p.values.iter().any(|v| v == s) {
            return Some(Value::Text(s.to_string()));
        }
        cx.say(
            "unknown-value",
            file,
            raw.at,
            format!(
                "{key} {} {s:?}, and its {what} are {takes}",
                if item { "holds" } else { "is" }
            ),
            format!(
                "write one of its {what}, or add {s} to {key} where it is declared \
                 (pile guide properties)"
            ),
        );
        None
    };
    let mut out: Vec<Value> = Vec::new();
    match &e.value.is {
        RawIs::List(_) if p.levels => cx.say(
            "wrong-value",
            file,
            e.value.at,
            format!(
                "{key} is a list, and its values are levels, so what carries it stands at one: \
                 {}",
                listed(&p.values, "or")
            ),
            "write the one level, as text".to_string(),
        ),
        RawIs::List(items) => {
            for item in items {
                if let Some(v) = one(cx, item, true).filter(|v| !out.contains(v)) {
                    out.push(v);
                }
            }
        }
        _ => out.extend(one(cx, &e.value, false)),
    }
    out
}

// ---------------------------------------------------------------- [pile]

fn pile_values(cx: &mut Ctx, tables: &[&Found], properties: &Properties) {
    // Each key of a pile's [pile], across its files, with each place it is
    // written.
    let mut keys: BTreeMap<(usize, String), Vec<(&Table, Given)>> = BTreeMap::new();
    for f in tables {
        let t = &f.table;
        for e in &t.entries {
            let key = e.key.word.as_str();
            if [ID, NAME, PATH, HEADLINE].contains(&key) {
                let from = match key {
                    HEADLINE => "its intent",
                    PATH => "where its .pile/ is",
                    _ => "its config",
                };
                cx.say(
                    "reserved-name",
                    &t.file,
                    e.key.at,
                    format!("a pile's {key} comes from {from}, and [pile] does not give it"),
                    "remove the key".to_string(),
                );
            }
        }
        let entries = row_entries(cx, t, &[ID, NAME, PATH, HEADLINE], PILE_KEYS);
        for g in given(cx, properties, t, entries, Some(PILE)) {
            keys.entry((f.pile, g.entry.key.word.clone()))
                .or_default()
                .push((t, g));
        }
    }
    for ((pile, key), written) in keys {
        if written.len() > 1 {
            let places: Vec<(&str, Position)> = written
                .iter()
                .map(|(t, g)| (t.file.as_str(), g.entry.key.at))
                .collect();
            twice(cx, &format!("[pile] {key}"), &places);
            continue;
        }
        let (t, g) = &written[0];
        let item = Item::Node(cx.pile_node(pile));
        add_values(cx, &item, &t.file, g);
    }
}

// ---------------------------------------------------------------- nodes

/// The nodes that exist, and those written but not read: declared twice,
/// or of a type that is not read. Nothing that names one of those is a
/// further finding.
pub(crate) struct Nodes {
    pub exist: BTreeSet<Node>,
    pub unread: BTreeSet<Node>,
}

/// A node's type, as its table gives it. None, with a finding, when the
/// type is not one a node may be. Some(false) when it is a type that is not
/// read, which is no further finding.
fn node_type_of(cx: &mut Ctx, t: &Table, types: &Types) -> Option<(String, bool)> {
    let Some(ty) = t.get(TYPE) else {
        missing(cx, t, TYPE, "a node is its type and its name");
        return None;
    };
    let of_type = text(cx, &t.file, ty)?;
    if of_type == PILE {
        cx.say(
            "reserved-name",
            &t.file,
            ty.value.at,
            "a pile is declared by its config, and no [[nodes]] table declares one".to_string(),
            "declare the pile with pile init in its directory".to_string(),
        );
        return None;
    }
    if types.unread.contains(&of_type) {
        return Some((of_type, false));
    }
    match types.exist.get(&of_type) {
        Some(row) if !row.edge => Some((of_type, true)),
        found => {
            let why = if found.is_some() {
                format!("{of_type} is an edge type, and a node's type is a node type")
            } else {
                format!("the type {of_type} is created by no aux pile")
            };
            cx.say(
                "unknown-type",
                &t.file,
                ty.value.at,
                why,
                format!(
                    "name a node type an aux pile creates, or create {of_type} in one \
                     (pile guide types)"
                ),
            );
            None
        }
    }
}

fn nodes(cx: &mut Ctx, tables: &[&Found], types: &Types, properties: &Properties) -> Nodes {
    let mut out = Nodes {
        exist: BTreeSet::new(),
        unread: BTreeSet::new(),
    };
    let mut declared: BTreeMap<Node, Vec<(&Found, Vec<Given>)>> = BTreeMap::new();
    for f in tables {
        let t = &f.table;
        let of_type = node_type_of(cx, t, types);
        let name = match t.get(NAME) {
            None => {
                missing(cx, t, NAME, "a node is its type and its name");
                None
            }
            Some(nm) => word(cx, &t.file, nm),
        };
        let entries = row_entries(cx, t, &[TYPE, NAME], NODE_KEYS);
        // What a declared property may be written on is known only of a
        // node whose type exists.
        let on = of_type
            .as_ref()
            .filter(|(_, read)| *read)
            .map(|(name, _)| name.as_str());
        let entries = given(cx, properties, t, entries, on);
        let (Some((of_type, read)), Some(name)) = (of_type, name) else {
            continue;
        };
        let node = Node::Named { of_type, name };
        if !read {
            out.unread.insert(node);
            continue;
        }
        declared.entry(node).or_default().push((f, entries));
    }

    for (node, written) in declared {
        let Node::Named { of_type, name } = &node else {
            unreachable!("a [[nodes]] table declares no pile");
        };
        if written.len() > 1 {
            let places: Vec<(&str, Position)> = written
                .iter()
                .map(|(f, _)| (f.table.file.as_str(), f.table.at))
                .collect();
            twice(cx, &format!("the node {of_type}:{name}"), &places);
            out.unread.insert(node);
            continue;
        }
        let (f, entries) = &written[0];
        let t = &f.table;
        cx.rows.node.push(NodeRow {
            node: node.clone(),
            of_type: of_type.clone(),
            home: cx.pile_node(f.pile),
        });
        let item = Item::Node(node.clone());
        cx.rows.at.push(At {
            item: item.clone(),
            file: shown(&t.file),
            at: t.at,
        });
        for g in entries {
            add_values(cx, &item, &t.file, g);
        }
        out.exist.insert(node);
    }
    out
}

// ---------------------------------------------------------------- edges

/// How a reference names a node, read off how it is written.
enum Reference {
    /// `@name`: a pile, by its name.
    Pile(String),
    /// `type:name`: any other node.
    Node { of_type: String, name: String },
}

fn reference(s: &str) -> Option<Reference> {
    if let Some(name) = s.strip_prefix('@') {
        return is_word(name).then(|| Reference::Pile(name.to_string()));
    }
    let (of_type, name) = s.split_once(':')?;
    (is_word(of_type) && is_word(name)).then(|| Reference::Node {
        of_type: of_type.to_string(),
        name: name.to_string(),
    })
}

/// One end of a link: the node, and where it is written, or where the link
/// is when the end is left out.
struct End {
    node: Node,
    at: Position,
    written: bool,
}

/// The node a link's end names. None when it names none; a finding says so
/// unless another finding already does.
fn end(cx: &mut Ctx, f: &Found, key: &str, nodes: &Nodes) -> Option<End> {
    let t = &f.table;
    let Some(e) = t.get(key) else {
        let at = t.get(TYPE).map_or(t.at, |e| e.value.at);
        return Some(End {
            node: cx.pile_node(f.pile),
            at,
            written: false,
        });
    };
    let s = text(cx, &t.file, e)?;
    let at = e.value.at;
    let no_such = |cx: &mut Ctx, message: String, fix: String| {
        cx.say("no-such-name", &t.file, at, message, fix);
        None
    };
    let node = match reference(&s) {
        None => {
            cx.say(
                "wrong-value",
                &t.file,
                at,
                format!(
                    "{key} is {s:?}, and a reference is \"@name\" for a pile, or \"type:name\" \
                     for any other node"
                ),
                "write the reference as \"@name\" or \"type:name\" (pile guide links)".to_string(),
            );
            return None;
        }
        Some(Reference::Pile(name)) => {
            let named: Vec<&&Pile> = cx.piles.iter().filter(|p| p.name == name).collect();
            match named.as_slice() {
                [one] => Node::Pile(one.id.clone()),
                [] => {
                    let unnamed = cx
                        .piles
                        .iter()
                        .find(|p| p.name.is_empty() && p.path.rsplit('/').next() == Some(&name));
                    let fix = match unnamed {
                        Some(p) => format!(
                            "the pile at {} has no name: pile set name {name} {} gives it this one",
                            shown(&p.path),
                            shown(&p.path)
                        ),
                        None => NAME_A_PILE.to_string(),
                    };
                    return no_such(cx, format!("{NO_PILE_NAMED}{name}"), fix);
                }
                // A name two piles claim names neither, and the config's
                // finding says so.
                _ => return None,
            }
        }
        Some(Reference::Node { of_type, name }) if of_type == PILE => {
            return no_such(
                cx,
                format!("a pile is referred to as \"@{name}\", never as \"pile:{name}\""),
                format!("write \"@{name}\""),
            );
        }
        Some(Reference::Node { of_type, name }) => {
            let node = Node::Named {
                of_type: of_type.clone(),
                name: name.clone(),
            };
            if nodes.unread.contains(&node) {
                return None;
            }
            if !nodes.exist.contains(&node) {
                return no_such(
                    cx,
                    format!("no node {of_type}:{name} is declared"),
                    format!(
                        "declare it in a [[nodes]] table, type = \"{of_type}\" and name = \
                         \"{name}\", or name a node that is declared"
                    ),
                );
            }
            node
        }
    };
    Some(End {
        node,
        at,
        written: true,
    })
}

/// A node as a sentence names it: a pile by its name, or by its path when it
/// has none, and any other node by its reference.
fn said(cx: &Ctx, node: &Node) -> String {
    match node {
        Node::Pile(id) => cx
            .piles
            .iter()
            .find(|p| &p.id == id)
            .map_or_else(|| id.clone(), |p| p.handle()),
        Node::Named { of_type, name } => format!("{of_type}:{name}"),
    }
}

fn type_of(node: &Node) -> &str {
    match node {
        Node::Pile(_) => PILE,
        Node::Named { of_type, .. } => of_type,
    }
}

/// A link's edge type, as its table gives it. None, with a finding unless
/// the type is not read, when it is not an edge type that exists.
fn edge_type_of<'t>(cx: &mut Ctx, t: &Table, types: &'t Types) -> Option<&'t TypeRow> {
    let Some(ty) = t.get(TYPE) else {
        missing(cx, t, TYPE, "every link is of an edge type");
        return None;
    };
    let of_type = text(cx, &t.file, ty)?;
    if types.unread.contains(&of_type) {
        return None;
    }
    if let Some(row) = types.exist.get(&of_type).filter(|r| r.edge) {
        return Some(row);
    }
    let why = if types.node_type(&of_type) {
        format!("{of_type} is a node type, and a link's type is an edge type")
    } else {
        format!("the edge type {of_type} is created by no aux pile")
    };
    cx.say(
        "unknown-type",
        &t.file,
        ty.value.at,
        why,
        format!(
            "name an edge type an aux pile creates, or create {of_type} in one (pile guide types)"
        ),
    );
    None
}

fn edges(cx: &mut Ctx, tables: &[&Found], types: &Types, nodes: &Nodes, properties: &Properties) {
    let mut written: BTreeMap<Edge, Vec<(&Found, Vec<Given>)>> = BTreeMap::new();
    for f in tables {
        let t = &f.table;
        let row = edge_type_of(cx, t, types);
        let ends = if t.get(SOURCE).is_none() && t.get(TARGET).is_none() {
            missing(
                cx,
                t,
                "source or target",
                "a link gives at least one of its ends",
            );
            None
        } else {
            Some((end(cx, f, SOURCE, nodes), end(cx, f, TARGET, nodes)))
        };
        let entries = row_entries(cx, t, &[TYPE, SOURCE, TARGET], EDGE_KEYS);
        let entries = given(cx, properties, t, entries, row.map(|r| r.name.as_str()));
        // A misspelled end, which row_entries refused, would be read as an
        // end left out, so the link would end at the wrong node.
        let misspelled = t
            .entries
            .iter()
            .any(|e| one_apart(&e.key.word, SOURCE) || one_apart(&e.key.word, TARGET));
        let (Some(row), Some((Some(source), Some(target))), false) = (row, ends, misspelled) else {
            continue;
        };
        if source.node == target.node {
            cx.say(
                "self-link",
                &t.file,
                t.at,
                "the link joins a node to itself, and a link joins two nodes".to_string(),
                "remove the link, or name another node at one end".to_string(),
            );
            continue;
        }
        if !ends_allowed(cx, t, row, &source, &target) {
            continue;
        }
        written
            .entry(Edge {
                source: source.node,
                of_type: row.name.clone(),
                target: target.node,
            })
            .or_default()
            .push((f, entries));
    }

    for (edge, at) in written {
        if at.len() > 1 {
            let places: Vec<(&str, Position)> = at
                .iter()
                .map(|(f, _)| (f.table.file.as_str(), f.table.at))
                .collect();
            let what = format!(
                "the link {} {} {}",
                said(cx, &edge.source),
                edge.of_type,
                said(cx, &edge.target)
            );
            twice(cx, &what, &places);
            continue;
        }
        let (f, entries) = &at[0];
        let t = &f.table;
        cx.rows.edge.push(edge.clone());
        let item = Item::Edge(edge);
        cx.rows.at.push(At {
            item: item.clone(),
            file: shown(&t.file),
            at: t.at,
        });
        for g in entries {
            add_values(cx, &item, &t.file, g);
        }
    }
}

/// Whether each end is of a node type the edge type allows. When neither
/// is, and the other way round both would be, one finding says so.
fn ends_allowed(cx: &mut Ctx, t: &Table, row: &TypeRow, source: &End, target: &End) -> bool {
    let fits = |list: &[String], node: &Node| list.iter().any(|n| n == type_of(node));
    let (s_ok, t_ok) = (
        fits(&row.source, &source.node),
        fits(&row.target, &target.node),
    );
    if s_ok && t_ok {
        return true;
    }
    let either = |list: &[String]| match list {
        [] => "no node type".to_string(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} or {last}", rest.join(", ")),
    };
    if fits(&row.source, &target.node) && fits(&row.target, &source.node) {
        let at = if target.written { target.at } else { source.at };
        cx.say(
            "wrong-end",
            &t.file,
            at,
            format!(
                "a link of type {} goes from {} to {}, and this one goes the other way",
                row.name,
                either(&row.source),
                either(&row.target)
            ),
            "exchange its source and its target".to_string(),
        );
        return false;
    }
    for (ok, end, key, list) in [
        (s_ok, source, SOURCE, &row.source),
        (t_ok, target, TARGET, &row.target),
    ] {
        if ok {
            continue;
        }
        let left_out = if end.written {
            String::new()
        } else {
            ", and an end left out is the pile that writes the link".to_string()
        };
        cx.say(
            "wrong-end",
            &t.file,
            end.at,
            format!(
                "the {key} of a link of type {} is {}, and this one's is {}{left_out}",
                row.name,
                either(list),
                type_of(&end.node)
            ),
            format!(
                "name a {} at the {key}, or use an edge type that allows {}",
                either(list),
                type_of(&end.node)
            ),
        );
    }
    false
}

#[cfg(test)]
mod tests {
    use super::one_apart;

    #[test]
    fn one_letter_added_removed_changed_or_swapped_is_one_apart() {
        for (a, b) in [
            ("targte", "target"),
            ("titel", "title"),
            ("descripton", "description"),
            ("sources", "source"),
            ("tyle", "type"),
        ] {
            assert!(one_apart(a, b), "{a} {b}");
        }
        for (a, b) in [
            ("target", "target"),
            ("port", "type"),
            ("labels", "title"),
            ("through", "source"),
        ] {
            assert!(!one_apart(a, b), "{a} {b}");
        }
    }
}
