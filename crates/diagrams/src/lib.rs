//! The diagrams a repository keeps, what doctor finds wrong with them, and
//! how one is drawn.
//!
//! A pile keeps its diagrams in its home's `diagrams/`, a file
//! `<name>.diagram` each, written in the format of multipile's diagrams
//! (github.com/multipile/diagrams): what a diagram shows, and never where.
//! That project reads a file, holds it to the rules every diagram and its
//! type are held to, paints it into a document, and writes the document as
//! a page or renders it as a picture, or writes the diagram as Mermaid,
//! which a review platform such as GitHub draws by itself. This crate finds the files among a
//! repository's declarations, and holds each to what only the repository
//! can say.
//!
//! A diagram says it in metadata, which the format keeps and never reads,
//! under the owner `pile` ([`meta`]): which node a box stands for, which
//! edge a line does, what the diagram should show, as Datalog programs, and
//! what it leaves out on purpose. Held to the graph, that gives doctor's
//! findings ([`findings`] of one, [`findings_in`] of every one the homes
//! hold), what a change touched of what a diagram stands for
//! ([`changes`]), what an edited diagram stands for that it did not
//! ([`swapped`]), and what it should show and does not ([`misses`]).
//!
//! multipile's diagrams also hint where a file's own choice draws worse
//! than another it could make. A hint is theirs, and is passed on among
//! doctor's findings as a note ([`hints`]).

use std::collections::BTreeSet;

use diagram_pipeline::document::{Report, Subject};
pub use diagram_pipeline::format;
use diagram_pipeline::format::finding::locate;
use piles::Homes;
use piles::doctor::{Finding, Severity};

mod checks;
pub mod meta;

pub use checks::{Draws, Graph, Standing, Stands, Swapped, swapped};

/// One diagram a pile keeps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagram {
    /// What it is typed by: its file's name, without `.diagram`.
    pub name: String,
    /// The home that holds it, from the top: `/lib/.pile`.
    pub home: String,
    /// The subtree its home covers, from the top: `/lib`. Its pile's path,
    /// when the home declares one.
    pub covers: String,
    /// Its file, from the top.
    pub path: String,
    /// What the file holds, or None when it is not UTF-8 text.
    pub source: Option<String>,
}

/// Every diagram the homes hold, in path order: each file directly in a
/// home's `diagrams/` whose name ends in `.diagram`, whether the home
/// declares a pile or not.
pub fn found(homes: &Homes) -> Vec<Diagram> {
    let mut all: Vec<Diagram> = homes
        .homes
        .iter()
        .flat_map(|home| {
            home.files.iter().filter_map(move |c| {
                Some(Diagram {
                    name: home.diagram(&c.path)?.to_string(),
                    home: home.dir.clone(),
                    covers: home.path.clone(),
                    path: c.path.clone(),
                    source: String::from_utf8(c.bytes.clone()).ok(),
                })
            })
        })
        .collect();
    all.sort_by(|a, b| a.path.cmp(&b.path));
    all
}

/// What is wrong with each diagram the homes hold, diagram by diagram in
/// path order, for `pile doctor` to report. `graph` is the graph of the
/// same files, given only when every pile's config reads: without it, a
/// diagram is held to what its file alone shows.
pub fn findings_in(homes: &Homes, graph: Option<Graph>) -> Vec<Finding> {
    found(homes)
        .iter()
        .flat_map(|d| findings(d, graph))
        .collect()
}

/// What is wrong with one diagram, in the order of the file: each rule of
/// its format it breaks; each word of `pile`'s metadata that is not one;
/// each box and line that stands for nothing; and, of what its includes
/// say it should show, each node and edge it does not. Every one is a
/// problem but `diagram-ignore-unneeded`, a note. Among them, for a
/// diagram that reads, is each hint of [`hints`], a note too.
///
/// Without a graph, only what the file alone shows is found.
pub fn findings(diagram: &Diagram, graph: Option<Graph>) -> Vec<Finding> {
    match held(diagram, graph) {
        Ok(held) => {
            let mut findings = held.findings;
            findings.extend(hints(diagram));
            findings.sort_by_key(|f| (f.line, f.column));
            findings
        }
        Err(unread) => unread,
    }
}

/// Where a diagram's own choice draws worse than another it could make,
/// as multipile's diagrams hint it: each a `diagram-hint`, a note at the
/// line and column of the choice, whose message ends with their code for
/// it and whose fix is what to write instead. A hint comes from the file
/// alone, so it needs no graph. It is advice: it stops nothing being drawn,
/// and the diagram is drawn as written. None for a diagram that does not
/// read.
pub fn hints(diagram: &Diagram) -> Vec<Finding> {
    let Some(source) = &diagram.source else {
        return Vec::new();
    };
    let Ok(read) = diagram_pipeline::format::read(source) else {
        return Vec::new();
    };
    diagram_pipeline::document::hints(&read.diagram)
        .into_iter()
        .map(|hint| {
            finding(
                "diagram-hint",
                &diagram.path,
                Some(locate(source, hint.span.offset)),
                format!("{} ({})", hint.message, hint.code),
                hint.help,
            )
        })
        .collect()
}

/// A diagram that reads, held to the repository once: its findings, in the
/// order of the file, what it stands for, and what it misses.
struct Held {
    findings: Vec<Finding>,
    standing: Standing,
    misses: Vec<String>,
}

/// Reads one diagram and holds it to the repository. A diagram that does
/// not read is the findings that say why.
fn held(diagram: &Diagram, graph: Option<Graph>) -> Result<Held, Vec<Finding>> {
    let Some(source) = &diagram.source else {
        return Err(vec![finding(
            "diagram-invalid",
            &diagram.path,
            None,
            "the diagram is not UTF-8 text, so it cannot be read".to_string(),
            "write it again as text: pile guide diagrams says what a diagram holds".to_string(),
        )]);
    };
    let read = diagram_pipeline::format::read(source).map_err(|found| {
        found
            .0
            .into_iter()
            .map(|f| {
                finding(
                    "diagram-invalid",
                    &diagram.path,
                    Some((f.line, f.column)),
                    format!("{} ({})", f.message, f.code),
                    f.help.unwrap_or_else(|| {
                        "pile guide diagrams says what a diagram holds".to_string()
                    }),
                )
            })
            .collect::<Vec<_>>()
    })?;
    let checks::Held {
        wrong,
        standing,
        misses,
    } = checks::hold(&read.diagram, graph);
    let mut findings: Vec<Finding> = wrong
        .into_iter()
        .map(|w| {
            let at = locate(source, w.offset);
            finding(w.code, &diagram.path, Some(at), w.message, w.fix)
        })
        .collect();
    findings.sort_by_key(|f| (f.line, f.column));
    Ok(Held {
        findings,
        standing,
        misses,
    })
}

/// How a finding of each code counts: its severity, and whether it stops
/// the diagram being drawn. A diagram that misses what it should show is
/// still true, only incomplete, so it is drawn. One with a box or a line
/// that stands for nothing, or any other problem, is not.
fn counts(code: &str) -> (Severity, bool) {
    match code {
        "diagram-ignore-unneeded" | "diagram-hint" => (Severity::Note, false),
        "diagram-misses-node" | "diagram-misses-link" => (Severity::Problem, false),
        _ => (Severity::Problem, true),
    }
}

/// Whether one of a diagram's findings stops the diagram being drawn.
pub fn stops_drawing(finding: &Finding) -> bool {
    counts(finding.code).1
}

/// What a diagram stands for: the node of each element that names one, and
/// the edge of each line that names one. Nothing for a diagram that does
/// not read, and without a graph.
pub fn standing(diagram: &Diagram, graph: Option<Graph>) -> Standing {
    held(diagram, graph)
        .map(|held| held.standing)
        .unwrap_or_default()
}

/// The nodes and the edges a diagram should show and does not, each as an
/// answer of a program writes it: `@name`, `type:name`, or an edge's
/// source, type and target. None for a diagram that does not read.
pub fn misses(diagram: &Diagram, graph: Graph) -> Vec<String> {
    held(diagram, Some(graph))
        .map(|held| held.misses)
        .unwrap_or_default()
}

/// Whether a diagram that reads says anything of the graph. One that does
/// not has the same findings with a graph and without one.
pub fn asks_graph(diagram: &diagram_pipeline::format::Diagram) -> bool {
    meta::read(diagram).asks_graph()
}

/// One of a diagram's findings, at a line and a column of its file, or at
/// the file alone. Its severity is its code's.
fn finding(
    code: &'static str,
    file: &str,
    at: Option<(usize, usize)>,
    message: String,
    fix: String,
) -> Finding {
    Finding {
        code,
        severity: counts(code).0,
        file: file.to_string(),
        line: at.map(|(line, _)| line),
        column: at.map(|(_, column)| column),
        message,
        fix,
    }
}

/// What a diagram is drawn as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum As {
    /// A page that loads and runs nothing, with its fonts in it.
    Html,
    /// A picture, at twice the diagram's size.
    Png,
    /// The diagram revealed, element by element.
    Gif,
    /// Mermaid text, which a review platform draws by itself: written by
    /// [`mermaid`], [`mermaid_diff`] and [`mermaid_marked`], not drawn.
    Mermaid,
}

impl As {
    pub const WORDS: [&'static str; 4] = ["html", "png", "gif", "mermaid"];

    pub fn word(self) -> &'static str {
        match self {
            As::Html => "html",
            As::Png => "png",
            As::Gif => "gif",
            As::Mermaid => "mermaid",
        }
    }

    /// What a file's ending says to draw: `.mmd` and `.mermaid` are Mermaid.
    pub fn from_ending(ending: &str) -> Option<As> {
        match ending {
            "mmd" => Some(As::Mermaid),
            word => As::from_word(word),
        }
    }

    pub fn from_word(word: &str) -> Option<As> {
        match word {
            "html" => Some(As::Html),
            "png" => Some(As::Png),
            "gif" => Some(As::Gif),
            "mermaid" => Some(As::Mermaid),
            _ => None,
        }
    }
}

/// A diagram drawn: the file's bytes, the size of the diagram, and how long
/// it moves, for a drawing that does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drawn {
    pub bytes: Vec<u8>,
    pub width: i32,
    pub height: i32,
    pub duration_ms: Option<u32>,
}

/// Draws a diagram that reads: still as a page or a picture, and revealed
/// as a gif.
pub fn draw(diagram: &diagram_pipeline::format::Diagram, as_: As) -> Result<Drawn, String> {
    use diagram_pipeline::document::Animation;
    let still = diagram_pipeline::document::document(diagram, Animation::None);
    let moving =
        (as_ == As::Gif).then(|| diagram_pipeline::document::document(diagram, Animation::Reveal));
    draw_documents(&still, moving.as_ref(), as_)
}

/// Draws a diagram's two versions as one: still, the second with what was
/// added, removed and changed marked, and listed under it; as a gif, the
/// first becoming the second. None when the two are of different types.
///
/// What changed is decided here, and multipile's diagrams draw exactly
/// that. They report what the two versions draw differently, and to that
/// report each element and line of `swapped` is added as changed: drawn
/// the same, it stands for something else. With nothing swapped, their
/// report is drawn as it is. Metadata that is only written differently is
/// no part of either, and marks nothing.
pub fn draw_diff(
    before: &diagram_pipeline::format::Diagram,
    after: &diagram_pipeline::format::Diagram,
    swapped: &Swapped,
    as_: As,
) -> Option<Result<Drawn, String>> {
    let report = diff_report(before, after, swapped)?;
    let still = diagram_pipeline::document::diff_document(before, after, &report, false).ok()?;
    let moving = match as_ {
        As::Gif => {
            Some(diagram_pipeline::document::diff_document(before, after, &report, true).ok()?)
        }
        _ => None,
    };
    Some(draw_documents(&still, moving.as_ref(), as_))
}

/// Draws a diagram with what a change touched marked: each element and
/// each line of `touched`, by its key, reported as changed. It is still, so
/// it is drawn as a page or a picture, and never as a gif.
pub fn draw_marked(
    diagram: &diagram_pipeline::format::Diagram,
    touched: &Touched,
    as_: As,
) -> Result<Drawn, String> {
    let report = touched_report(touched);
    let still = diagram_pipeline::document::changed_document(diagram, &report);
    draw_documents(&still, None, as_)
}

/// What two versions draw differently, as multipile's diagrams report it,
/// with each element and line of `swapped` added as changed. None when the
/// two are of different types.
fn diff_report(
    before: &diagram_pipeline::format::Diagram,
    after: &diagram_pipeline::format::Diagram,
    swapped: &Swapped,
) -> Option<Report> {
    let mut report = diagram_pipeline::document::compare(before, after).ok()?;
    for key in &swapped.elements {
        report.change(Subject::element(key));
    }
    for (from, to) in &swapped.lines {
        report.change(Subject::line(from, to));
    }
    Some(report)
}

/// Each element and each line of `touched`, by its key, reported as
/// changed.
fn touched_report(touched: &Touched) -> Report {
    Report {
        changed: touched
            .elements
            .iter()
            .map(Subject::element)
            .chain(
                touched
                    .lines
                    .iter()
                    .map(|(from, to)| Subject::line(from, to)),
            )
            .collect(),
        ..Report::default()
    }
}

/// A diagram written as Mermaid, which a review platform such as GitHub
/// draws by itself: Mermaid lays it out, so it can look nothing like the
/// page or the picture, and shows what the file says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mermaid {
    /// The Mermaid, with no fence around it, ending in a line break.
    pub text: String,
    /// The marks it uses, of `added`, `removed` and `changed`, in that
    /// order: each element marked carries `+`, `−` or `~` in its label.
    pub marks: Vec<&'static str>,
    /// One line that says what each mark used means; empty for none.
    pub legend: String,
    /// What the file says that Mermaid cannot show, each once.
    pub dropped: Vec<&'static str>,
}

fn write_mermaid(
    marked: &diagram_pipeline::change::Marked,
    source: &str,
    touched: bool,
) -> Mermaid {
    let options = diagram_pipeline::mermaid::Options {
        source: Some(source.to_string()),
    };
    let written = diagram_pipeline::mermaid::write(marked, &options);
    let legend = if touched {
        // Only what the change touched is marked, and only as changed.
        if written.marks.is_empty() {
            String::new()
        } else {
            "~ stands for what this change touched".to_string()
        }
    } else {
        diagram_pipeline::mermaid::legend(&written.marks)
    };
    Mermaid {
        text: written.text,
        marks: written.marks.iter().map(|mark| mark.word()).collect(),
        legend,
        dropped: written.dropped,
    }
}

/// A diagram that reads, written as Mermaid, with nothing marked. `source`
/// is what its first lines say it was drawn from.
pub fn mermaid(diagram: &diagram_pipeline::format::Diagram, source: &str) -> Mermaid {
    write_mermaid(
        &diagram_pipeline::change::Marked::plain(diagram.clone()),
        source,
        false,
    )
}

/// A diagram's two versions written as Mermaid in one: the second, with
/// what [`draw_diff`] marks marked, and what only the first had put back
/// where it stood. None when the two are of different types.
pub fn mermaid_diff(
    before: &diagram_pipeline::format::Diagram,
    after: &diagram_pipeline::format::Diagram,
    swapped: &Swapped,
    source: &str,
) -> Option<Mermaid> {
    let report = diff_report(before, after, swapped)?;
    let marked =
        diagram_pipeline::change::Marked::from_report(before.clone(), after.clone(), report)
            .ok()?;
    Some(write_mermaid(&marked, source, false))
}

/// A diagram written as Mermaid with what a change touched marked, as
/// [`draw_marked`] marks it.
pub fn mermaid_marked(
    diagram: &diagram_pipeline::format::Diagram,
    touched: &Touched,
    source: &str,
) -> Mermaid {
    let marked = diagram_pipeline::change::Marked::from_report(
        diagram.clone(),
        diagram.clone(),
        touched_report(touched),
    )
    .expect("a diagram is of its own type");
    write_mermaid(&marked, source, true)
}

/// A document written as a page, rendered as a picture, or, given the
/// document that moves, as a gif.
fn draw_documents(
    still: &diagram_pipeline::document::Document,
    moving: Option<&diagram_pipeline::document::Document>,
    as_: As,
) -> Result<Drawn, String> {
    let (width, height) = (still.width, still.height);
    match (as_, moving) {
        (As::Html, _) => Ok(Drawn {
            bytes: diagram_pipeline::html::page(still, &diagram_pipeline::html::Options::default())
                .into_bytes(),
            width,
            height,
            duration_ms: None,
        }),
        (As::Png, _) => diagram_pipeline::render::Renderer::new()
            .still(still, diagram_pipeline::render::StillFormat::Png, None)
            .map(|bytes| Drawn {
                bytes,
                width,
                height,
                duration_ms: None,
            })
            .map_err(|e| e.to_string()),
        (As::Gif, Some(moving)) => diagram_pipeline::render::Renderer::new()
            .animation(moving, diagram_pipeline::render::MotionFormat::Gif, 25)
            .map(|bytes| Drawn {
                bytes,
                width: moving.width,
                height: moving.height,
                duration_ms: Some(moving.duration_ms),
            })
            .map_err(|e| e.to_string()),
        (As::Gif, None) => {
            Err("it is still, so it is drawn as html or png, not as a gif".to_string())
        }
        (As::Mermaid, _) => {
            Err("Mermaid is written, not drawn: pile writes it with mermaid".to_string())
        }
    }
}

/// What a change touched of what a diagram stands for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Touched {
    /// The piles alone, each once, in the order the file draws them, as
    /// an answer of a program writes one: `@name`.
    pub piles: Vec<String>,
    /// Every node and then every edge, each once, as an answer of a
    /// program writes it: `@name`, `type:name`, or an edge's source, type
    /// and target.
    pub references: Vec<String>,
    /// The keys of the elements that stand for a touched node.
    pub elements: Vec<String>,
    /// The two keys of each line that stands for a touched edge.
    pub lines: Vec<(String, String)>,
}

impl Touched {
    pub fn is_empty(&self) -> bool {
        self.references.is_empty()
    }
}

/// How a diagram changed since a revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// Its file is new.
    Added,
    /// Its file changed.
    Edited,
    /// Its file did not change, and something it stands for was touched: a
    /// pile, another node, or an edge.
    Piles(Touched),
    /// Its file is gone.
    Removed,
}

impl Change {
    pub fn word(&self) -> &'static str {
        match self {
            Change::Added => "added",
            Change::Edited => "edited",
            Change::Piles(_) => "piles",
            Change::Removed => "removed",
        }
    }

    /// What the change touched of what the diagram stands for, for a
    /// diagram whose file did not change.
    pub fn touched(&self) -> Option<&Touched> {
        match self {
            Change::Piles(touched) => Some(touched),
            _ => None,
        }
    }
}

/// One diagram, how a change touched it, and what it should show and does
/// not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub diagram: Diagram,
    pub change: Option<Change>,
    /// As [`misses`] gives them, in the working copy. Empty for a diagram
    /// that is gone, and when there is no graph.
    pub misses: Vec<String>,
}

/// Each diagram there is now, and each that is gone, in path order, with
/// how it changed since a revision, or None. `then` are the diagrams at the
/// revision, and `now` those of the working copy. `graph` is the working
/// copy's. What the change touched is its caller's to say:
/// `touched_piles` the ids of the piles whose files changed, and `touched`
/// the other nodes and the edges that were added, removed or changed.
pub fn changes(
    then: &[Diagram],
    now: &[Diagram],
    graph: Option<Graph>,
    touched_piles: &BTreeSet<String>,
    touched: &graph::Touched,
) -> Vec<Listed> {
    let mut out: Vec<Listed> = now
        .iter()
        .map(|diagram| listed(then, diagram, graph, touched_piles, touched))
        .collect();
    for gone in then
        .iter()
        .filter(|d| !now.iter().any(|n| n.path == d.path))
    {
        out.push(Listed {
            diagram: gone.clone(),
            change: Some(Change::Removed),
            misses: Vec::new(),
        });
    }
    out.sort_by(|a, b| a.diagram.path.cmp(&b.diagram.path));
    out
}

/// One diagram of the working copy, as [`changes`] lists it. The diagram is
/// held to the repository once, for what the change touched of it and for
/// what it misses.
pub fn listed(
    then: &[Diagram],
    diagram: &Diagram,
    graph: Option<Graph>,
    touched_piles: &BTreeSet<String>,
    touched: &graph::Touched,
) -> Listed {
    let held = held(diagram, graph).ok();
    let change = match then.iter().find(|d| d.path == diagram.path) {
        None => Some(Change::Added),
        Some(before) if before.source != diagram.source => Some(Change::Edited),
        Some(_) => {
            let touched = held.as_ref().map_or_else(Touched::default, |held| {
                touched_in(&held.standing, graph, touched_piles, touched)
            });
            (!touched.is_empty()).then_some(Change::Piles(touched))
        }
    };
    Listed {
        diagram: diagram.clone(),
        change,
        misses: held.map_or_else(Vec::new, |held| held.misses),
    }
}

/// What a change touched of what one diagram stands for. Nothing for a
/// diagram that does not read.
pub fn touched_of(
    diagram: &Diagram,
    graph: Option<Graph>,
    touched_piles: &BTreeSet<String>,
    touched: &graph::Touched,
) -> Touched {
    held(diagram, graph).map_or_else(
        |_| Touched::default(),
        |held| touched_in(&held.standing, graph, touched_piles, touched),
    )
}

/// What a change touched of what a diagram stands for.
fn touched_in(
    standing: &Standing,
    graph: Option<Graph>,
    touched_piles: &BTreeSet<String>,
    touched: &graph::Touched,
) -> Touched {
    let mut out = Touched::default();
    // Without a graph a diagram stands for nothing.
    let Some(g) = graph else {
        return out;
    };
    let add = |list: &mut Vec<String>, said: String| {
        if !list.contains(&said) {
            list.push(said);
        }
    };
    for element in &standing.elements {
        let is_touched = match &element.node {
            graph::Node::Pile(id) => touched_piles.contains(id),
            node => touched.nodes.contains(node),
        };
        if !is_touched {
            continue;
        }
        let said = g.db.symbol(&element.node);
        if matches!(element.node, graph::Node::Pile(_)) {
            add(&mut out.piles, said.clone());
        }
        add(&mut out.references, said);
        out.elements.push(element.key.clone());
    }
    for line in &standing.lines {
        if !touched.edges.contains(&line.edge) {
            continue;
        }
        add(&mut out.references, g.db.written(&line.edge));
        out.lines.push((line.from.clone(), line.to.clone()));
    }
    out
}

#[cfg(test)]
mod tests;
