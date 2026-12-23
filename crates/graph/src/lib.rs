//! What a repository declares, as ten base relations: rows of `node`,
//! `prop`, `edge`, `edge_prop`, `type`, `type_prop`, `allows`, `value`, `at`
//! and `prop_at`. Each row's type below says what one row of it holds, and
//! [`Relations`] holds them all.
//!
//! Every reader of a declaration file produces these rows and nothing else,
//! so whatever is built on them, a check or a query, never reads a file
//! itself. There are two readers:
//!
//! - [`piles`]: each pile, from its config and its intent, as `piles` reads
//!   them.
//! - [`declarations`]: every `.toml` file in a pile's home, read by the reader
//!   in [`toml`], then checked in [`checks`]. Only what checks becomes a row,
//!   and only a link whose references name nodes becomes an edge. Each one
//!   that does not is a finding, as `pile doctor` reports it.
//!
//! The types are not nodes, since nothing joins one. They have rows of
//! their own: `type`, `type_prop` and `allows`. A declared property has the
//! same rows, as a type of sort `property`, and a row of `value` for each
//! value it may take.
//!
//! What is derived stays derived. Which pile holds which, and which pile a
//! path is in, are worked out as `piles` works them out, and are not rows
//! here.
//!
//! One thing is read off the rows alone, for whoever has two states of one
//! repository: [`touched`] says which nodes and edges differ between them.
//!
//! Nothing here writes, and nothing here knows how a repository is stored.

use std::collections::{BTreeMap, BTreeSet};

use piles::config::{AUX, KEY_ID, KEY_NAME};
use piles::doctor::{Finding, Severity};
use piles::{Pile, Position, Structure, intent, is_toml, shown};
use storage::{Content, FileKind};

pub use checks::no_pile_named;

pub mod checks;
pub mod toml;

/// The node type every pile is, and nothing else is. The format creates it,
/// and it is the one type no aux pile does.
pub const PILE: &str = "pile";

/// The properties of a pile.
pub const ID: &str = "id";
pub const NAME: &str = "name";
pub const PATH: &str = "path";
pub const HEADLINE: &str = "headline";

/// A node, by its identity.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Node {
    /// A pile, by its id. So a pile is the same node after it moves.
    Pile(String),
    /// Any other node, by its type and its name, across the repository.
    /// Where it is declared is its home, a column of `node`, and no part of
    /// its identity.
    Named { of_type: String, name: String },
}

impl Node {
    /// How a file names the node: `@name` for a pile, given its name, and
    /// `type:name` for any other node. None for a pile with no name.
    pub fn reference(&self, pile_name: &str) -> Option<String> {
        match self {
            Node::Pile(_) if pile_name.is_empty() => None,
            Node::Pile(_) => Some(piles::typed(pile_name)),
            Node::Named { of_type, name } => Some(format!("{of_type}:{name}")),
        }
    }
}

/// An edge, by its identity: its source, its type and its target. So there
/// is at most one edge of one type between two nodes, wherever its link is
/// written. It is also the row of `edge(Edge, Source, Type, Target)`, since
/// the three decide the edge. No edge joins a node to itself.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Edge {
    pub source: Node,
    pub of_type: String,
    pub target: Node,
}

/// What `at` and `prop_at` say where it is written: a node, an edge or a
/// type.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Item {
    Node(Node),
    Edge(Edge),
    /// A type or a declared property an aux pile creates, by its name.
    Type(String),
}

impl From<Node> for Item {
    fn from(n: Node) -> Item {
        Item::Node(n)
    }
}

impl From<Edge> for Item {
    fn from(e: Edge) -> Item {
        Item::Edge(e)
    }
}

impl Item {
    fn is_type(&self, name: &str) -> bool {
        matches!(self, Item::Type(t) if t == name)
    }

    fn is_node(&self, node: &Node) -> bool {
        matches!(self, Item::Node(n) if n == node)
    }

    fn is_edge(&self, edge: &Edge) -> bool {
        matches!(self, Item::Edge(e) if e == edge)
    }
}

/// A property's value: one TOML value, or one item of a list. A date is
/// held as the text it is written as.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Value {
    /// Any string. A pile's name is one too.
    Text(String),
    Integer(i64),
    /// A number with a fraction, as it is written, so that it compares.
    Float(String),
    Boolean(bool),
}

impl std::fmt::Display for Value {
    /// The value as text prints it: a string as it is, unquoted.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Text(s) | Value::Float(s) => f.write_str(s),
            Value::Integer(n) => n.fmt(f),
            Value::Boolean(b) => b.fmt(f),
        }
    }
}

/// A row of `node(Node, Type, Home)`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeRow {
    pub node: Node,
    pub of_type: String,
    pub home: Node,
}

/// A row of `prop(Node, Property, Value)`. An unset property has no row.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Prop {
    pub node: Node,
    pub property: String,
    pub value: Value,
}

/// A row of `edge_prop(Edge, Property, Value)`. An unset property has no
/// row.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EdgeProp {
    pub edge: Edge,
    pub property: String,
    pub value: Value,
}

/// A row of `at(Item, File, Line, Column)`: where a node or an edge is
/// written. The file is a `:/` path.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct At {
    pub item: Item,
    pub file: String,
    pub at: Position,
}

/// A row of `prop_at(Item, Property, File, Line, Column)`: where one
/// property's value is written. A value no file writes, such as a pile's
/// path, has no row.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PropAt {
    pub item: Item,
    pub property: String,
    pub file: String,
    pub at: Position,
}

/// What a row of `type` is: the type of nodes, the type of edges, or a
/// declared property.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Sort {
    Node,
    Edge,
    Property,
}

impl Sort {
    /// The word a query and an answer write it as.
    pub fn word(self) -> &'static str {
        match self {
            Sort::Node => "node",
            Sort::Edge => "edge",
            Sort::Property => "property",
        }
    }
}

/// One end of an edge, or `on`: what a declared property may be written
/// on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum End {
    Source,
    Target,
    On,
}

impl End {
    /// The word a query and an answer write it as.
    pub fn word(self) -> &'static str {
        match self {
            End::Source => "source",
            End::Target => "target",
            End::On => "on",
        }
    }
}

/// A row of `type(Type, Sort, Home)`: a type or a declared property an aux
/// pile creates. Neither is a node: nothing joins one. `pile`, which the
/// format creates, has no row.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TypeOf {
    pub name: String,
    pub sort: Sort,
    /// The aux pile whose `.pile/` creates it.
    pub home: Node,
}

/// A row of `type_prop(Type, Property, Value)`: the `title` and
/// `description` of a type or a declared property, an edge type's `do` and
/// `dont`, and a declared property's `kind`, [`LEVELS`] or [`ONE_OF`], by
/// which key gave its values.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TypeProp {
    pub of_type: String,
    pub property: String,
    pub value: Value,
}

/// A row of `allows(EdgeType, End, NodeType)`: a node type one end of an
/// edge type may be, `pile` among them. For a declared property, the first
/// column is the property, the end is [`End::On`], and the last column is
/// one thing it may be written on: `pile`, a node type or an edge type.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Allows {
    pub edge_type: String,
    pub end: End,
    pub node_type: String,
}

/// A row of `value(Property, Value, Rank, Means)`: one value a declared
/// property may take, and what it means. The rank is its place among the
/// property's values as they are written, from 1. It orders levels, from
/// least to most, and says nothing of the values of a one-of property.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ValueRow {
    pub property: String,
    pub rank: usize,
    pub value: String,
    pub means: String,
}

/// The property of a declared property's `type_prop` that says which key
/// gave its values, and the two words it holds.
pub const KIND: &str = "kind";
pub const LEVELS: &str = "levels";
pub const ONE_OF: &str = "one-of";

/// The base relations of a repository, each sorted.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Relations {
    pub node: Vec<NodeRow>,
    pub prop: Vec<Prop>,
    pub edge: Vec<Edge>,
    pub edge_prop: Vec<EdgeProp>,
    pub at: Vec<At>,
    pub prop_at: Vec<PropAt>,
    pub types: Vec<TypeOf>,
    pub type_prop: Vec<TypeProp>,
    pub allows: Vec<Allows>,
    /// The rows of `value`, each property's in the order of their rank.
    pub value: Vec<ValueRow>,
}

impl Relations {
    /// The value of a node's property. None when it is unset.
    pub fn value(&self, node: &Node, property: &str) -> Option<&Value> {
        self.prop
            .iter()
            .find(|p| &p.node == node && p.property == property)
            .map(|p| &p.value)
    }

    /// Where a node is written.
    pub fn at(&self, node: &Node) -> Option<&At> {
        self.at.iter().find(|a| a.item.is_node(node))
    }

    /// Every value of a node's property, a list's in their sorted order.
    pub fn values(&self, node: &Node, property: &str) -> Vec<&Value> {
        self.prop
            .iter()
            .filter(|p| &p.node == node && p.property == property)
            .map(|p| &p.value)
            .collect()
    }

    /// The nodes at home in a pile, other than the pile itself, in order.
    pub fn at_home(&self, pile: &Node) -> Vec<&NodeRow> {
        self.node
            .iter()
            .filter(|n| &n.home == pile && &n.node != pile)
            .collect()
    }

    /// Where a node's property's value is written.
    pub fn prop_at(&self, node: &Node, property: &str) -> Option<&PropAt> {
        self.prop_at
            .iter()
            .find(|p| p.item.is_node(node) && p.property == property)
    }

    /// The node's row, when it is a node.
    pub fn node(&self, node: &Node) -> Option<&NodeRow> {
        self.node.iter().find(|n| &n.node == node)
    }

    /// The row of the node of a type and a name, when one is declared. A
    /// pile is not found this way: it is found by its id.
    pub fn named(&self, of_type: &str, name: &str) -> Option<&NodeRow> {
        self.node.iter().find(
            |n| matches!(&n.node, Node::Named { of_type: t, name: m } if t == of_type && m == name),
        )
    }

    /// The pile a node is at home in. A pile is at home in itself.
    pub fn home(&self, node: &Node) -> Option<&Node> {
        self.node(node).map(|n| &n.home)
    }

    /// The edge of a type from one node to another, when a link declares it.
    pub fn edge(&self, source: &Node, of_type: &str, target: &Node) -> Option<&Edge> {
        self.edge
            .iter()
            .find(|e| &e.source == source && e.of_type == of_type && &e.target == target)
    }

    /// The node types and edge types an aux pile creates, in order.
    pub fn types_of(&self, pile: &Node) -> Vec<&TypeOf> {
        self.types
            .iter()
            .filter(|t| &t.home == pile && t.sort != Sort::Property)
            .collect()
    }

    /// The declared properties an aux pile declares, in order.
    pub fn properties_of(&self, pile: &Node) -> Vec<&TypeOf> {
        self.types
            .iter()
            .filter(|t| &t.home == pile && t.sort == Sort::Property)
            .collect()
    }

    /// Whether a name is a declared property.
    pub fn declared(&self, name: &str) -> bool {
        self.type_of(name).is_some_and(|t| t.sort == Sort::Property)
    }

    /// The values a declared property may take, in the order of their rank.
    pub fn values_of(&self, property: &str) -> Vec<&ValueRow> {
        self.value
            .iter()
            .filter(|v| v.property == property)
            .collect()
    }

    /// One value of a declared property, when it is one of its values.
    pub fn value_of(&self, property: &str, value: &str) -> Option<&ValueRow> {
        self.value
            .iter()
            .find(|v| v.property == property && v.value == value)
    }

    /// The row of a type or a declared property, when an aux pile creates
    /// one of that name.
    pub fn type_of(&self, name: &str) -> Option<&TypeOf> {
        self.types.iter().find(|t| t.name == name)
    }

    /// The value of a type's property. None when it is unset.
    pub fn type_value(&self, name: &str, property: &str) -> Option<&Value> {
        self.type_prop
            .iter()
            .find(|p| p.of_type == name && p.property == property)
            .map(|p| &p.value)
    }

    /// The node types one end of an edge type may be, in sorted order. With
    /// [`End::On`], what a declared property may be written on.
    pub fn allowed(&self, edge_type: &str, end: End) -> Vec<&str> {
        self.allows
            .iter()
            .filter(|a| a.edge_type == edge_type && a.end == end)
            .map(|a| a.node_type.as_str())
            .collect()
    }

    /// Where a type is written: the table that creates it.
    pub fn type_at(&self, name: &str) -> Option<&At> {
        self.at.iter().find(|a| a.item.is_type(name))
    }

    /// Every value of an edge's property, a list's in their sorted order.
    pub fn edge_values(&self, edge: &Edge, property: &str) -> Vec<&Value> {
        self.edge_prop
            .iter()
            .filter(|p| &p.edge == edge && p.property == property)
            .map(|p| &p.value)
            .collect()
    }

    /// Where an edge is written: the table of its link.
    pub fn edge_at(&self, edge: &Edge) -> Option<&At> {
        self.at.iter().find(|a| a.item.is_edge(edge))
    }

    fn sort(&mut self) {
        self.node.sort();
        self.prop.sort();
        self.edge.sort();
        self.edge_prop.sort();
        self.at.sort();
        self.prop_at.sort();
        self.types.sort();
        self.type_prop.sort();
        self.allows.sort();
        self.value.sort();
    }

    fn extend(&mut self, other: Relations) {
        self.node.extend(other.node);
        self.prop.extend(other.prop);
        self.edge.extend(other.edge);
        self.edge_prop.extend(other.edge_prop);
        self.at.extend(other.at);
        self.prop_at.extend(other.prop_at);
        self.types.extend(other.types);
        self.type_prop.extend(other.type_prop);
        self.allows.extend(other.allows);
        self.value.extend(other.value);
        self.sort();
    }
}

/// Every row these declaration files declare: their piles, and what the
/// piles' `.toml` files declare that checks. What does not check is left
/// out, and `pile doctor` reports it ([`findings`]). The piles are what
/// crates/layout located among the same files.
pub fn relations(s: &Structure, files: &[Content]) -> Relations {
    let mut r = piles(s);
    r.extend(declarations(&s.ordered(), files).relations);
    r
}

/// What the `.toml` files declare, as rows, and what is wrong with them.
#[derive(Debug, Default)]
pub struct Declared {
    pub relations: Relations,
    /// Each one names its file from the top, as doctor's findings do.
    pub findings: Vec<Finding>,
    /// Each `[[properties]]` table that declares nothing, since it has a
    /// finding.
    pub unread: Vec<Unread>,
}

/// A `[[properties]]` table that declares no property, since it has a
/// finding: a key of its name is a key of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unread {
    /// The name the table gives, when it gives one as text.
    pub name: Option<String>,
    /// Its file, from the top, as a finding names it.
    pub file: String,
    /// The line the table starts at, counting from one.
    pub line: usize,
}

/// A finding at a place in a declaration file: a line and a column, or the
/// file alone.
pub(crate) fn finding(
    code: &'static str,
    severity: Severity,
    file: &str,
    at: Option<Position>,
    message: impl Into<String>,
    fix: impl Into<String>,
) -> Finding {
    Finding {
        code,
        severity,
        file: file.to_string(),
        line: at.map(|p| p.line),
        column: at.map(|p| p.column),
        message: message.into(),
        fix: fix.into(),
    }
}

/// Reads every `.toml` file in the home of one of these piles, and checks
/// what it declares: the reader in [`toml`] turns each file into tables,
/// and [`checks`] holds them to the format, in the order its module gives.
/// A file in a home that is no pile's here is skipped: doctor says what
/// that home is.
pub fn declarations(piles: &[&Pile], files: &[Content]) -> Declared {
    let mut findings = Vec::new();
    let mut found = Vec::new();
    let mut unread = Vec::new();
    for c in files {
        if !is_toml(&c.path) {
            continue;
        }
        let Some(i) = piles
            .iter()
            .enumerate()
            .filter(|(_, p)| p.in_home(&c.path).is_some())
            .max_by_key(|(_, p)| p.home.len())
            .map(|(i, _)| i)
        else {
            continue;
        };
        let pile = piles[i];
        if c.kind == FileKind::Symlink {
            findings.push(finding(
                "unreadable-declaration",
                Severity::Problem,
                &c.path,
                None,
                "the file is a symbolic link, and a declaration file is a file",
                "replace the link with the file it points to",
            ));
            continue;
        }
        let read = toml::read(&c.path, &c.bytes);
        findings.extend(read.findings);
        for table in read.tables {
            let declares = match table.header {
                toml::Header::NodeType | toml::Header::EdgeType => Some("a type is created"),
                toml::Header::Property => Some("a property is declared"),
                _ => None,
            };
            if let Some(declares) = declares.filter(|_| pile.kind != AUX) {
                findings.push(finding(
                    "types-outside-aux",
                    Severity::Problem,
                    &table.file,
                    Some(table.at),
                    format!("{declares} only in an aux pile, and this pile is not one"),
                    format!(
                        "move the table to an aux pile, or make this pile one: its config says \
                         kind = {AUX} (pile guide aux)"
                    ),
                ));
                if table.header == toml::Header::Property {
                    unread.push(checks::unread(&table));
                }
                continue;
            }
            found.push(checks::Found { pile: i, table });
        }
    }
    let mut relations = Relations::default();
    unread.extend(checks::check(piles, found, &mut findings, &mut relations));
    unread.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
    relations.sort();
    findings.sort_by(|a, b| (&a.file, a.line, a.column).cmp(&(&b.file, b.line, b.column)));
    Declared {
        relations,
        findings,
        unread,
    }
}

/// What is wrong with the `.toml` files of these piles, for `pile doctor`
/// to report, and the rows built on the way: the piles, and what their
/// `.toml` files declare that checks. Doctor passes the piles whose config
/// reads, so a pile whose config is refused has its own finding first, and
/// its files are not read. When every config reads, the rows are the ones
/// [`relations`] gives of the same files.
pub fn findings(piles: &[Pile], files: &[Content]) -> (Relations, Vec<Finding>) {
    let refs: Vec<&Pile> = piles.iter().collect();
    let declared = declarations(&refs, files);
    let mut r = Relations::default();
    for pile in &refs {
        add_pile(&mut r, pile);
    }
    r.extend(declared.relations);
    (r, declared.findings)
}

/// What differs between the rows of two states of a repository.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Touched {
    /// The nodes that are not piles. A pile is touched by its files, which
    /// `piles::changes` says, and is never among these.
    pub nodes: BTreeSet<Node>,
    pub edges: BTreeSet<Edge>,
}

/// The nodes that are not piles, and the edges, that one state has and the
/// other does not, or whose properties differ between the two: a row of
/// `prop` or `edge_prop` in one and not in the other. Where a thing is
/// written is never a change, so a table moved to another line, file or
/// pile touches nothing, and `at` and `prop_at` are not read.
pub fn touched(then: &Relations, now: &Relations) -> Touched {
    type Said<'r> = BTreeSet<(&'r str, &'r Value)>;
    fn nodes(r: &Relations) -> BTreeMap<&Node, Said<'_>> {
        let mut out: BTreeMap<&Node, Said> = BTreeMap::new();
        for n in &r.node {
            if matches!(n.node, Node::Named { .. }) {
                out.entry(&n.node).or_default();
            }
        }
        for p in &r.prop {
            if let Some(said) = out.get_mut(&p.node) {
                said.insert((&p.property, &p.value));
            }
        }
        out
    }
    fn edges(r: &Relations) -> BTreeMap<&Edge, Said<'_>> {
        let mut out: BTreeMap<&Edge, Said> = r.edge.iter().map(|e| (e, Said::new())).collect();
        for p in &r.edge_prop {
            if let Some(said) = out.get_mut(&p.edge) {
                said.insert((&p.property, &p.value));
            }
        }
        out
    }
    fn differing<T: Ord + Clone>(
        then: &BTreeMap<&T, Said<'_>>,
        now: &BTreeMap<&T, Said<'_>>,
    ) -> BTreeSet<T> {
        then.keys()
            .chain(now.keys())
            .filter(|k| then.get(*k) != now.get(*k))
            .map(|k| (*k).clone())
            .collect()
    }
    Touched {
        nodes: differing(&nodes(then), &nodes(now)),
        edges: differing(&edges(then), &edges(now)),
    }
}

/// The rows the piles declare: each pile a node of type [`PILE`], at its
/// config, line 1, column 1, with its id, name, path and headline.
pub fn piles(s: &Structure) -> Relations {
    let mut r = Relations::default();
    for pile in s.ordered() {
        add_pile(&mut r, pile);
    }
    r.sort();
    r
}

fn add_pile(r: &mut Relations, pile: &Pile) {
    let node = Node::Pile(pile.id.clone());
    let config = shown(&pile.config_path());
    r.node.push(NodeRow {
        node: node.clone(),
        of_type: PILE.to_string(),
        home: node.clone(),
    });
    r.at.push(At {
        item: node.clone().into(),
        file: config.clone(),
        at: Position { line: 1, column: 1 },
    });

    let mut prop = |property: &str, value: Value, written: Option<(String, Position)>| {
        r.prop.push(Prop {
            node: node.clone(),
            property: property.to_string(),
            value,
        });
        if let Some((file, at)) = written {
            r.prop_at.push(PropAt {
                item: node.clone().into(),
                property: property.to_string(),
                file,
                at,
            });
        }
    };
    let in_config = |key| pile.config.at.get(key).map(|at| (config.clone(), *at));
    prop(ID, Value::Text(pile.id.clone()), in_config(KEY_ID));
    if !pile.name.is_empty() {
        prop(NAME, Value::Text(pile.name.clone()), in_config(KEY_NAME));
    }
    prop(PATH, Value::Text(shown(&pile.path)), None);
    let headline = pile.headline();
    if !headline.is_empty() {
        let written = pile
            .intent
            .as_deref()
            .and_then(intent::headline_at)
            .map(|at| (shown(&pile.intent_path()), at));
        prop(HEADLINE, Value::Text(headline), written);
    }
}
