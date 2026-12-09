//! Declared properties: the rows a `[[properties]]` table becomes, what a
//! key named as one is held to, and the finding each mistake gives.

mod common;

use common::read;
use graph::*;
use storage::memory::Memory;
use storage::{State, Storage};

const TOP: &str = "11111111111111111111111111111111";
const WORDS: &str = "22222222222222222222222222222222";
const API: &str = "33333333333333333333333333333333";
const APP: &str = "44444444444444444444444444444444";

const V: &str = "version = \"gitpile/1\"\n";

const TYPES: &str = r#"version = "gitpile/1"

[[node-types]]
name = "external"

[[edge-types]]
name = "uses"
source = ["pile"]
target = ["pile", "external"]
"#;

/// A measure on piles and externals, and a one-of property on piles and
/// links of type uses.
const PROPERTIES: &str = r#"version = "gitpile/1"

[[properties]]
name = "sensitivity"
on = ["pile", "external"]
title = "how careful a change has to be"
levels = [
  { name = "low", means = "drafts and experiments" },
  { name = "high", means = "what its users rely on" },
  { name = "critical", means = "what a release is built from" },
]

[[properties]]
name = "labels"
on = ["pile", "uses"]
one-of = [
  { name = "shipped", means = "users install it" },
  { name = "support", means = "only the people working here run it" },
]
"#;

const WHERE: &str = "/words/.pile/properties.toml";

fn pile(id: &str) -> Node {
    Node::Pile(id.to_string())
}

fn git() -> Node {
    Node::Named {
        of_type: "external".into(),
        name: "git".into(),
    }
}

fn text(s: &str) -> Value {
    Value::Text(s.to_string())
}

/// An unnamed top, the aux pile `@words` with [`TYPES`], `@api` and `@app`,
/// and then each file given.
fn repository(files: &[(&str, &str)]) -> Memory {
    let mut m = Memory::new();
    let mut declare = |dir: &str, config: String| {
        m.write(&format!("{dir}.pile/config"), config);
        m.write(&format!("{dir}.pile/intent.md"), "What it is.\n");
    };
    declare("/", piles::config::render(TOP, ""));
    declare(
        "/words/",
        piles::config::render_kind(piles::config::AUX, WORDS, "words"),
    );
    declare("/api/", piles::config::render(API, "api"));
    declare("/app/", piles::config::render(APP, "app"));
    m.write("/words/.pile/types.toml", TYPES);
    for (path, text) in files {
        m.write(path, *text);
    }
    m
}

fn declared(m: &Memory) -> Declared {
    let found = m.declarations(&State::Working).unwrap();
    let s = layout::locate(&found, common::LAYOUTS).unwrap().structure;
    declarations(&s.ordered(), &found)
}

fn found(d: &Declared) -> Vec<(&str, &str, Option<usize>, Option<usize>)> {
    d.findings
        .iter()
        .map(|f| (f.code, f.file.as_str(), f.line, f.column))
        .collect()
}

/// The findings of the repository whose aux pile declares `body` under the
/// version, as each one's code, line and column.
fn declaring(body: &str) -> (Declared, Vec<(&'static str, usize, usize)>) {
    let d = declared(&repository(&[(WHERE, &format!("{V}{body}"))]));
    let seen = d
        .findings
        .iter()
        .map(|f| {
            assert_eq!(f.file, WHERE);
            (f.code, f.line.unwrap(), f.column.unwrap())
        })
        .collect();
    (d, seen)
}

/// The findings of the repository that declares [`PROPERTIES`] and whose
/// pile `@app` writes `body` under the version.
fn giving(body: &str) -> (Declared, Vec<(&'static str, usize, usize)>) {
    let file = "/app/.pile/app.toml";
    let d = declared(&repository(&[
        (WHERE, PROPERTIES),
        (file, &format!("{V}{body}")),
    ]));
    let seen = d
        .findings
        .iter()
        .map(|f| {
            assert_eq!(f.file, file);
            (f.code, f.line.unwrap(), f.column.unwrap())
        })
        .collect();
    (d, seen)
}

#[test]
fn a_declared_property_is_a_type_row_of_sort_property_with_what_it_is_on_and_its_kind() {
    let d = declared(&repository(&[(WHERE, PROPERTIES)]));
    assert!(d.findings.is_empty(), "{:?}", d.findings);
    let r = &d.relations;
    let seen: Vec<(&str, Sort, &Node)> = r
        .types
        .iter()
        .map(|t| (t.name.as_str(), t.sort, &t.home))
        .collect();
    assert_eq!(
        seen,
        [
            ("external", Sort::Node, &pile(WORDS)),
            ("labels", Sort::Property, &pile(WORDS)),
            ("sensitivity", Sort::Property, &pile(WORDS)),
            ("uses", Sort::Edge, &pile(WORDS)),
        ]
    );
    // A declared property is no type a node or a link may be of.
    let names =
        |rows: Vec<&TypeOf>| -> Vec<String> { rows.iter().map(|t| t.name.clone()).collect() };
    assert_eq!(names(r.types_of(&pile(WORDS))), ["external", "uses"]);
    assert_eq!(
        names(r.properties_of(&pile(WORDS))),
        ["labels", "sensitivity"]
    );
    assert!(r.declared("labels") && !r.declared("uses") && !r.declared("port"));

    assert_eq!(r.allowed("sensitivity", End::On), ["external", "pile"]);
    assert_eq!(r.allowed("labels", End::On), ["pile", "uses"]);
    assert!(r.allowed("labels", End::Source).is_empty());

    assert_eq!(r.type_value("sensitivity", KIND), Some(&text(LEVELS)));
    assert_eq!(r.type_value("labels", KIND), Some(&text(ONE_OF)));
    assert_eq!(
        r.type_value("sensitivity", "title"),
        Some(&text("how careful a change has to be"))
    );
    assert_eq!(r.type_value("labels", "title"), None);

    // It is written where its table starts, and its title where that is.
    let at = r.type_at("sensitivity").unwrap();
    assert_eq!(
        (at.file.as_str(), at.at.line, at.at.column),
        (":/words/.pile/properties.toml", 3, 1)
    );
    let title = r
        .prop_at
        .iter()
        .find(|p| p.item == Item::Type("sensitivity".into()) && p.property == "title")
        .unwrap();
    assert_eq!((title.at.line, title.at.column), (6, 9));
}

#[test]
fn value_has_a_row_for_each_value_ranked_from_1_in_the_order_they_are_written() {
    let d = declared(&repository(&[(WHERE, PROPERTIES)]));
    let seen: Vec<(&str, &str, usize, &str)> = d
        .relations
        .value
        .iter()
        .map(|v| {
            (
                v.property.as_str(),
                v.value.as_str(),
                v.rank,
                v.means.as_str(),
            )
        })
        .collect();
    assert_eq!(
        seen,
        [
            ("labels", "shipped", 1, "users install it"),
            (
                "labels",
                "support",
                2,
                "only the people working here run it"
            ),
            ("sensitivity", "low", 1, "drafts and experiments"),
            ("sensitivity", "high", 2, "what its users rely on"),
            ("sensitivity", "critical", 3, "what a release is built from"),
        ]
    );
    let r = &d.relations;
    assert_eq!(r.values_of("sensitivity").len(), 3);
    assert_eq!(r.value_of("sensitivity", "high").map(|v| v.rank), Some(2));
    assert!(r.value_of("sensitivity", "shipped").is_none());
}

#[test]
fn a_value_given_for_a_declared_property_is_a_row_on_a_pile_a_node_and_a_link() {
    let (d, seen) = giving(
        r#"[pile]
sensitivity = "critical"
labels = ["support", "shipped", "support"]

[[nodes]]
type = "external"
name = "git"
sensitivity = "low"

[[edges]]
type = "uses"
target = "@api"
labels = "shipped"
"#,
    );
    assert_eq!(seen, []);
    let r = &d.relations;
    assert_eq!(r.values(&pile(APP), "sensitivity"), [&text("critical")]);
    // A one-of property may be given as a list, each item once.
    assert_eq!(
        r.values(&pile(APP), "labels"),
        [&text("shipped"), &text("support")]
    );
    assert_eq!(r.values(&git(), "sensitivity"), [&text("low")]);
    let uses = r.edge(&pile(APP), "uses", &pile(API)).unwrap();
    assert_eq!(r.edge_values(uses, "labels"), [&text("shipped")]);
    // Where the value is written is where any property's is.
    let at = r.prop_at(&pile(APP), "labels").unwrap();
    assert_eq!((at.at.line, at.at.column), (4, 10));
}

#[test]
fn a_declared_property_left_unset_is_no_row_and_no_finding() {
    let (d, seen) = giving("[pile]\ntitle = \"the app\"\n");
    assert_eq!(seen, []);
    assert!(d.relations.values(&pile(APP), "sensitivity").is_empty());
    // An empty list gives nothing, and is no finding either.
    let (d, seen) = giving("[pile]\nlabels = []\n");
    assert_eq!(seen, []);
    assert!(d.relations.prop.is_empty());
}

#[test]
fn a_value_that_is_not_one_of_the_property_s_values_is_an_unknown_value_and_no_row() {
    let (d, seen) = giving("[pile]\nsensitivity = \"hgih\"\n");
    assert_eq!(seen, [("unknown-value", 3, 15)]);
    assert!(d.relations.prop.is_empty());
    let f = &d.findings[0];
    assert_eq!(
        f.message,
        "sensitivity is \"hgih\", and its levels are low, high and critical"
    );

    // Each item of a list is held on its own, at the item, and the items
    // that are values are still rows.
    let (d, seen) = giving("[pile]\nlabels = [\"shipped\", \"core\", \"docs\"]\n");
    assert_eq!(seen, [("unknown-value", 3, 22), ("unknown-value", 3, 30)]);
    assert_eq!(d.relations.values(&pile(APP), "labels"), [&text("shipped")]);

    // On a node and on a link too.
    let (d, seen) = giving(
        "[[nodes]]\ntype = \"external\"\nname = \"git\"\nsensitivity = \"medium\"\n\n\
         [[edges]]\ntype = \"uses\"\ntarget = \"@api\"\nlabels = \"core\"\n",
    );
    assert_eq!(seen, [("unknown-value", 5, 15), ("unknown-value", 10, 10)]);
    // The node and the link are still read, without the value.
    assert!(d.relations.node(&git()).is_some());
    assert_eq!(d.relations.edge.len(), 1);
    assert!(d.relations.prop.is_empty() && d.relations.edge_prop.is_empty());
}

#[test]
fn a_value_of_the_wrong_form_is_a_wrong_value() {
    for (body, at) in [
        // Not text.
        ("[pile]\nsensitivity = 3\n", (3, 15)),
        ("[pile]\nsensitivity = { name = \"low\" }\n", (3, 15)),
        ("[pile]\nlabels = true\n", (3, 10)),
        // A list where levels are declared: a pile stands at one level.
        ("[pile]\nsensitivity = [\"low\", \"high\"]\n", (3, 15)),
        // An item of a one-of list that is not text.
        ("[pile]\nlabels = [\"shipped\", 7]\n", (3, 22)),
    ] {
        let (d, seen) = giving(body);
        assert_eq!(seen, [("wrong-value", at.0, at.1)], "{body}");
        let r = &d.relations;
        assert!(r.values(&pile(APP), "sensitivity").is_empty(), "{body}");
        // The items of a one-of list that are values are still rows.
        let labels: &[&Value] = if body.contains("7") {
            &[&text("shipped")]
        } else {
            &[]
        };
        assert_eq!(r.values(&pile(APP), "labels"), labels, "{body}");
    }
}

#[test]
fn a_property_named_one_letter_from_a_key_a_table_takes_is_a_reserved_name() {
    // Given anywhere, such a key is refused as the key misspelled, so the
    // name is refused where it is declared, whatever its on lists.
    for name in ["targets", "tile", "typ", "nmae", "sources", "descriptions"] {
        let (d, seen) = declaring(&format!(
            "[[properties]]\nname = \"{name}\"\non = [\"uses\"]\n\
             one-of = [{{ name = \"a\", means = \"b\" }}]\n"
        ));
        assert_eq!(seen, [("reserved-name", 3, 8)], "{name}");
        assert!(d.relations.type_of(name).is_none(), "{name}");
    }
    let (d, _) = declaring(
        "[[properties]]\nname = \"targets\"\non = [\"uses\"]\n\
         one-of = [{ name = \"a\", means = \"b\" }]\n",
    );
    assert_eq!(
        d.findings[0].message,
        "targets is one letter from target, a key the format gives, so where it is written it \
         could not be told from target misspelled"
    );
    assert_eq!(
        d.findings[0].fix,
        "give the declared property a name further from target"
    );
    // A name two letters away is a property, and so is one near a key no
    // table takes, such as paths.
    for name in ["targeted", "titles2", "paths"] {
        let (d, seen) = declaring(&format!(
            "[[properties]]\nname = \"{name}\"\non = [\"uses\"]\n\
             one-of = [{{ name = \"a\", means = \"b\" }}]\n"
        ));
        assert_eq!(seen, [], "{name}");
        assert!(d.relations.type_of(name).is_some(), "{name}");
    }
}

#[test]
fn an_empty_on_is_a_wrong_value_and_the_property_does_not_exist() {
    let d = declared(&repository(&[
        (
            WHERE,
            &format!(
                "{V}[[properties]]\nname = \"tier\"\non = []\n\
                 one-of = [{{ name = \"paid\", means = \"it is billed\" }}]\n"
            ),
        ),
        (
            "/app/.pile/pile.toml",
            &format!("{V}[pile]\ntier = \"anything\"\n"),
        ),
    ]));
    assert_eq!(found(&d), [("wrong-value", WHERE, Some(4), Some(6))]);
    assert_eq!(
        d.findings[0].message,
        "on is an empty list, and a declared property is on at least one thing: pile, a node \
         type or an edge type"
    );
    // Its name is a key of its own again.
    assert!(d.relations.type_of("tier").is_none());
    assert_eq!(d.relations.values(&pile(APP), "tier"), [&text("anything")]);
}

#[test]
fn a_near_key_that_is_not_read_is_not_warned_of() {
    // Written twice in [pile], neither is read, and the one finding at
    // each place is all there is.
    let d = declared(&repository(&[
        (WHERE, PROPERTIES),
        (
            "/app/.pile/a.toml",
            &format!("{V}[pile]\nsensitivty = \"high\"\n"),
        ),
        (
            "/app/.pile/b.toml",
            &format!("{V}[pile]\nsensitivty = \"low\"\n"),
        ),
    ]));
    assert_eq!(
        found(&d),
        [
            ("declared-twice", "/app/.pile/a.toml", Some(3), Some(1)),
            ("declared-twice", "/app/.pile/b.toml", Some(3), Some(1))
        ]
    );
    assert!(d.relations.values(&pile(APP), "sensitivty").is_empty());

    // On a node written twice, and on a link that is not read.
    let (_, seen) = giving(
        "[[nodes]]\ntype = \"external\"\nname = \"git\"\nsensitivty = \"high\"\n\n\
         [[nodes]]\ntype = \"external\"\nname = \"git\"\n\n\
         [[edges]]\ntype = \"uses\"\ntarget = \"@app\"\nlables = \"shipped\"\n",
    );
    assert_eq!(
        seen,
        [
            ("declared-twice", 2, 1),
            ("declared-twice", 7, 1),
            ("self-link", 11, 1)
        ]
    );
}

#[test]
fn a_declared_property_on_something_its_on_does_not_list_is_a_wrong_on_at_the_key() {
    // labels is on pile and uses, and sensitivity on pile and external.
    let (d, seen) = giving(
        "[[nodes]]\ntype = \"external\"\nname = \"git\"\nlabels = \"shipped\"\n\n\
         [[edges]]\ntype = \"uses\"\ntarget = \"@api\"\nsensitivity = \"low\"\n",
    );
    assert_eq!(seen, [("wrong-on", 5, 1), ("wrong-on", 10, 1)]);
    assert_eq!(
        d.findings[0].message,
        "labels is a declared property on pile and uses, and this is a node of type external, \
         so nothing would check it here"
    );
    // The value is no row, even though it is one of the property's values.
    assert!(d.relations.prop.is_empty() && d.relations.edge_prop.is_empty());
    assert!(d.relations.node(&git()).is_some());
    assert_eq!(d.relations.edge.len(), 1);

    // A property on no pile is wrong on [pile].
    let d = declared(&repository(&[
        (
            WHERE,
            &format!(
                "{V}[[properties]]\nname = \"tier\"\non = [\"external\"]\n\
                 one-of = [{{ name = \"paid\", means = \"it is billed\" }}]\n"
            ),
        ),
        (
            "/app/.pile/pile.toml",
            &format!("{V}[pile]\ntier = \"paid\"\n"),
        ),
    ]));
    assert_eq!(
        found(&d),
        [("wrong-on", "/app/.pile/pile.toml", Some(3), Some(1))]
    );
}

#[test]
fn a_key_one_letter_from_a_declared_property_is_a_warning_and_is_still_read() {
    use piles::doctor::Severity;
    // sensitivity is on pile and external, and labels on pile and uses.
    let (d, seen) = giving(
        r#"[pile]
sensitivty = "high"
owner = "the parser team"

[[nodes]]
type = "external"
name = "git"
sensitivitty = "nothing checks this"
label = "shipped"

[[edges]]
type = "uses"
target = "@api"
lables = ["anything", 2]
sensitivit = "low"
"#,
    );
    // One letter removed, one added, and two side by side swapped. A far
    // key, such as owner, is no finding. Neither is a near key on something
    // the property's on does not list: label on a node, and sensitivit on
    // a link.
    assert_eq!(
        seen,
        [
            ("near-property", 3, 1),
            ("near-property", 9, 1),
            ("near-property", 15, 1)
        ]
    );
    assert!(d.findings.iter().all(|f| f.severity == Severity::Warning));
    assert_eq!(
        d.findings[0].message,
        "sensitivty is one letter from sensitivity, a declared property on a pile. It is read \
         as a key of its own, so nothing holds what it gives to the values of sensitivity"
    );
    assert_eq!(
        d.findings[0].fix,
        "if sensitivity is meant, rename the key to it. If sensitivty is a key of its own, \
         leave it as it is"
    );
    assert!(d.findings[1].message.contains("on a node of type external"));
    assert!(d.findings[2].message.contains("on a link of type uses"));

    // Each is read as any key of its own is, with whatever it gives.
    let r = &d.relations;
    assert_eq!(r.values(&pile(APP), "sensitivty"), [&text("high")]);
    assert_eq!(r.values(&pile(APP), "owner"), [&text("the parser team")]);
    assert_eq!(
        r.values(&git(), "sensitivitty"),
        [&text("nothing checks this")]
    );
    assert_eq!(r.values(&git(), "label"), [&text("shipped")]);
    let uses = r.edge(&pile(APP), "uses", &pile(API)).unwrap();
    assert_eq!(
        r.edge_values(uses, "lables"),
        [&text("anything"), &Value::Integer(2)]
    );
    assert_eq!(r.edge_values(uses, "sensitivit"), [&text("low")]);
    assert!(r.prop_at(&pile(APP), "sensitivty").is_some());
}

#[test]
fn a_key_near_a_property_is_not_warned_of_when_it_is_one_or_the_property_does_not_exist() {
    // label and labels are both declared on a pile: each is itself, and is
    // held to its own values.
    let d = declared(&repository(&[
        (
            WHERE,
            &format!(
                "{PROPERTIES}\n[[properties]]\nname = \"label\"\non = [\"pile\"]\n\
                 one-of = [{{ name = \"main\", means = \"the one to read first\" }}]\n"
            ),
        ),
        (
            "/app/.pile/pile.toml",
            &format!("{V}[pile]\nlabel = \"main\"\nlabels = \"shipped\"\n"),
        ),
    ]));
    assert_eq!(found(&d), []);

    // A table with a finding declares nothing, so nothing is near it.
    let d = declared(&repository(&[
        (
            WHERE,
            &format!("{V}[[properties]]\nname = \"tier\"\non = [\"pile\"]\n"),
        ),
        (
            "/app/.pile/pile.toml",
            &format!("{V}[pile]\ntiers = \"paid\"\n"),
        ),
    ]));
    assert_eq!(found(&d), [("wrong-value", WHERE, Some(2), Some(1))]);
    assert_eq!(d.relations.values(&pile(APP), "tiers"), [&text("paid")]);
}

#[test]
fn a_declared_key_written_twice_in_pile_is_declared_twice_and_each_is_still_checked() {
    let d = declared(&repository(&[
        (WHERE, PROPERTIES),
        (
            "/app/.pile/a.toml",
            &format!("{V}[pile]\nsensitivity = \"hgih\"\n"),
        ),
        (
            "/app/.pile/b.toml",
            &format!("{V}[pile]\nsensitivity = \"high\"\n"),
        ),
    ]));
    assert_eq!(
        found(&d),
        [
            ("declared-twice", "/app/.pile/a.toml", Some(3), Some(1)),
            ("unknown-value", "/app/.pile/a.toml", Some(3), Some(15)),
            ("declared-twice", "/app/.pile/b.toml", Some(3), Some(1)),
        ]
    );
    assert!(d.relations.prop.is_empty());
}

#[test]
fn each_mistake_in_a_properties_table_is_one_finding_and_the_property_does_not_exist() {
    let value = "{ name = \"a\", means = \"the first\" }";
    let cases: Vec<(String, &str, (usize, usize))> = vec![
        // A required key is not given: at the table's header.
        (
            format!("[[properties]]\non = [\"pile\"]\none-of = [{value}]\n"),
            "missing-key",
            (2, 1),
        ),
        (
            format!("[[properties]]\nname = \"x\"\none-of = [{value}]\n"),
            "missing-key",
            (2, 1),
        ),
        // A value's name or means is not given: at its inline table.
        (
            "[[properties]]\nname = \"x\"\non = [\"pile\"]\nlevels = [{ name = \"a\" }]\n".into(),
            "missing-key",
            (5, 11),
        ),
        (
            "[[properties]]\nname = \"x\"\non = [\"pile\"]\nlevels = [{ means = \"m\" }]\n".into(),
            "missing-key",
            (5, 11),
        ),
        // A key the table, or a value, does not take.
        (
            format!(
                "[[properties]]\nname = \"x\"\non = [\"pile\"]\none-of = [{value}]\nrequired = true\n"
            ),
            "unknown-key",
            (6, 1),
        ),
        (
            "[[properties]]\nname = \"x\"\non = [\"pile\"]\n\
             levels = [{ name = \"a\", means = \"m\", rank = 1 }]\n"
                .into(),
            "unknown-key",
            (5, 38),
        ),
        // A nested header is no way to write the values.
        (
            "[[properties]]\nname = \"x\"\non = [\"pile\"]\n\n[[properties.levels]]\n\
             name = \"a\"\nmeans = \"m\"\n"
                .into(),
            "unknown-key",
            (6, 14),
        ),
        // A key that is not what it takes.
        (
            format!("[[properties]]\nname = \"Not A Word\"\non = [\"pile\"]\none-of = [{value}]\n"),
            "wrong-value",
            (3, 8),
        ),
        (
            format!("[[properties]]\nname = \"x\"\non = \"pile\"\none-of = [{value}]\n"),
            "wrong-value",
            (4, 6),
        ),
        (
            format!(
                "[[properties]]\nname = \"x\"\non = [\"pile\"]\ntitle = 3\none-of = [{value}]\n"
            ),
            "wrong-value",
            (5, 9),
        ),
        (
            "[[properties]]\nname = \"x\"\non = [\"pile\"]\nlevels = \"a\"\n".into(),
            "wrong-value",
            (5, 10),
        ),
        (
            "[[properties]]\nname = \"x\"\non = [\"pile\"]\nlevels = [\"a\", \"b\"]\n".into(),
            "wrong-value",
            (5, 11),
        ),
        (
            "[[properties]]\nname = \"x\"\non = [\"pile\"]\nlevels = []\n".into(),
            "wrong-value",
            (5, 10),
        ),
        (
            "[[properties]]\nname = \"x\"\non = [\"pile\"]\n\
             levels = [{ name = \"Not A Word\", means = \"m\" }]\n"
                .into(),
            "wrong-value",
            (5, 20),
        ),
        (
            "[[properties]]\nname = \"x\"\non = [\"pile\"]\n\
             levels = [{ name = \"a\", means = 3 }]\n"
                .into(),
            "wrong-value",
            (5, 33),
        ),
        // Both levels and one-of, at the second, or neither, at the header.
        (
            format!(
                "[[properties]]\nname = \"x\"\non = [\"pile\"]\nlevels = [{value}]\none-of = [{value}]\n"
            ),
            "wrong-value",
            (6, 10),
        ),
        (
            "[[properties]]\nname = \"x\"\non = [\"pile\"]\n".into(),
            "wrong-value",
            (2, 1),
        ),
        // A name in on that is neither pile nor a type.
        (
            format!(
                "[[properties]]\nname = \"x\"\non = [\"pile\", \"service\"]\none-of = [{value}]\n"
            ),
            "unknown-type",
            (4, 15),
        ),
        // A name the format keeps.
        (
            format!("[[properties]]\nname = \"title\"\non = [\"pile\"]\none-of = [{value}]\n"),
            "reserved-name",
            (3, 8),
        ),
        (
            format!("[[properties]]\nname = \"headline\"\non = [\"pile\"]\none-of = [{value}]\n"),
            "reserved-name",
            (3, 8),
        ),
        (
            format!("[[properties]]\nname = \"pile\"\non = [\"pile\"]\none-of = [{value}]\n"),
            "reserved-name",
            (3, 8),
        ),
    ];
    for (body, code, at) in &cases {
        let (d, seen) = declaring(body);
        assert_eq!(seen, [(*code, at.0, at.1)], "{body}");
        assert!(
            !d.relations.types.iter().any(|t| t.sort == Sort::Property),
            "{body}"
        );
        assert!(d.relations.value.is_empty(), "{body}");
    }
}

#[test]
fn a_property_a_value_or_a_name_written_twice_is_declared_twice_at_each_place() {
    let one = "[[properties]]\nname = \"x\"\non = [\"pile\"]\n\
               one-of = [{ name = \"a\", means = \"m\" }]\n";
    // One property in two tables.
    let (d, seen) = declaring(&format!("{one}\n{one}"));
    assert_eq!(seen, [("declared-twice", 3, 8), ("declared-twice", 8, 8)]);
    assert!(!d.relations.declared("x"));

    // Two values of one property with one name.
    let (d, seen) = declaring(
        "[[properties]]\nname = \"x\"\non = [\"pile\"]\nlevels = [\n\
         \x20 { name = \"a\", means = \"m\" },\n\x20 { name = \"a\", means = \"n\" },\n]\n",
    );
    assert_eq!(seen, [("declared-twice", 6, 12), ("declared-twice", 7, 12)]);
    assert!(!d.relations.declared("x"));

    // A type and a declared property share no name: neither is read, and a
    // link of the type is no further finding.
    let d = declared(&repository(&[
        (WHERE, &format!("{V}{}", one.replace("\"x\"", "\"uses\""))),
        (
            "/app/.pile/links.toml",
            &format!("{V}[[edges]]\ntype = \"uses\"\ntarget = \"@api\"\n"),
        ),
    ]));
    assert_eq!(
        found(&d),
        [
            ("declared-twice", WHERE, Some(3), Some(8)),
            (
                "declared-twice",
                "/words/.pile/types.toml",
                Some(7),
                Some(8)
            ),
        ]
    );
    assert!(d.relations.type_of("uses").is_none());
    assert!(d.relations.edge.is_empty());
}

#[test]
fn a_property_table_with_a_finding_declares_nothing_and_its_name_is_a_key_of_its_own() {
    // The measure has a mistake, so sensitivity is checked nowhere: any
    // value is a row, on anything, as for a key nobody declares.
    let d = declared(&repository(&[
        (
            WHERE,
            &PROPERTIES.replace(
                "on = [\"pile\", \"external\"]",
                "on = [\"pile\", \"service\"]",
            ),
        ),
        (
            "/app/.pile/app.toml",
            &format!(
                "{V}[pile]\nsensitivity = \"hgih\"\n\n[[edges]]\ntype = \"uses\"\n\
                 target = \"@api\"\nsensitivity = 3\n"
            ),
        ),
    ]));
    assert_eq!(found(&d), [("unknown-type", WHERE, Some(5), Some(15))]);
    let r = &d.relations;
    assert!(!r.declared("sensitivity") && r.declared("labels"));
    assert!(r.values_of("sensitivity").is_empty());
    assert_eq!(r.values(&pile(APP), "sensitivity"), [&text("hgih")]);
    let uses = r.edge(&pile(APP), "uses", &pile(API)).unwrap();
    assert_eq!(r.edge_values(uses, "sensitivity"), [&Value::Integer(3)]);
}

#[test]
fn a_property_on_a_type_that_is_not_read_does_not_exist_and_is_no_further_finding() {
    let d = declared(&repository(&[
        (
            "/words/.pile/more.toml",
            &format!("{V}[[node-types]]\nname = \"service\"\ntitle = 3\n"),
        ),
        (
            WHERE,
            &format!(
                "{V}[[properties]]\nname = \"tier\"\non = [\"service\"]\n\
                 one-of = [{{ name = \"paid\", means = \"it is billed\" }}]\n"
            ),
        ),
    ]));
    assert_eq!(
        found(&d),
        [("wrong-value", "/words/.pile/more.toml", Some(4), Some(9))]
    );
    assert!(!d.relations.declared("tier"));
}

#[test]
fn a_properties_table_outside_an_aux_pile_declares_nothing() {
    let d = declared(&repository(&[
        ("/app/.pile/properties.toml", PROPERTIES),
        (
            "/app/.pile/pile.toml",
            &format!("{V}[pile]\nsensitivity = \"anything\"\n"),
        ),
    ]));
    assert_eq!(
        found(&d),
        [
            (
                "types-outside-aux",
                "/app/.pile/properties.toml",
                Some(3),
                Some(1)
            ),
            (
                "types-outside-aux",
                "/app/.pile/properties.toml",
                Some(13),
                Some(1)
            ),
        ]
    );
    assert_eq!(
        d.findings[0].message,
        "a property is declared only in an aux pile, and this pile is not one"
    );
    assert_eq!(
        d.relations.values(&pile(APP), "sensitivity"),
        [&text("anything")]
    );
}

#[test]
fn a_repository_that_declares_no_property_reads_as_it_did_before_there_were_any() {
    // Every key is a key of its own, whatever it is named and whatever it
    // gives, on a pile, a node and a link.
    let m = repository(&[(
        "/app/.pile/app.toml",
        &format!(
            "{V}[pile]\nsensitivity = \"hgih\"\nlabels = [\"core\", 7]\n\n[[nodes]]\n\
             type = \"external\"\nname = \"git\"\nsensitivity = 3\n\n[[edges]]\n\
             type = \"uses\"\ntarget = \"@api\"\nlabels = \"anything\"\n"
        ),
    )]);
    let d = declared(&m);
    assert_eq!(found(&d), []);
    let r = read(&m, &State::Working).unwrap();
    assert!(r.value.is_empty());
    assert!(r.types.iter().all(|t| t.sort != Sort::Property));
    assert!(r.allows.iter().all(|a| a.end != End::On));
    assert!(r.type_prop.iter().all(|p| p.property != KIND));
    assert_eq!(r.values(&pile(APP), "sensitivity"), [&text("hgih")]);
    assert_eq!(
        r.values(&pile(APP), "labels"),
        [&text("core"), &Value::Integer(7)]
    );
    assert_eq!(r.values(&git(), "sensitivity"), [&Value::Integer(3)]);
    let uses = r.edge(&pile(APP), "uses", &pile(API)).unwrap();
    assert_eq!(r.edge_values(uses, "labels"), [&text("anything")]);
}
