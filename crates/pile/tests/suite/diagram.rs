//! A pile's diagrams: what `pile doctor` finds wrong with them, and how
//! `pile diagram render` draws one.

use crate::harness::*;

/// A diagram of the two piles, each box standing for one by its id.
fn deps() -> String {
    format!(
        "diagram dependency version=1 {{\n  title \"What the app depends on\"\n  \
         desc \"The app depends on the library.\"\n  box app pile:id=\"{}\"\n  \
         box lib{} focal=#true\n  line app lib\n}}\n",
        id_of("app"),
        lib_id()
    )
}

/// How the box of the library says which pile it stands for.
fn lib_id() -> String {
    format!(" pile:id=\"{}\"", id_of("lib"))
}

/// Two piles, app and lib, each explained, and app keeping one diagram.
fn with_diagram() -> Repo {
    let r = Repo::new();
    r.declare("app", "app", "app");
    r.intent("app", "The application.\n");
    r.declare("lib", "lib", "lib");
    r.intent("lib", "The library.\n");
    r.write("app/.pile/diagrams/deps.diagram", &deps());
    r.commit("declare");
    r
}

/// The codes of the problems doctor finds, in the order it lists them.
fn problems(v: &serde_json::Value) -> Vec<String> {
    v["piles"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|row| row["problems"].as_array().unwrap().clone())
        .map(|f| f["code"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn a_diagram_that_reads_is_no_finding_and_no_unread_file() {
    let r = with_diagram();
    let v = r.result(&["doctor"]);
    assert_eq!(v["total"]["problems"], 0, "{v}");
    assert_eq!(
        v["total"]["notes"], 0,
        "a diagram is read, so it is no unread file: {v}"
    );
}

#[test]
fn a_file_in_diagrams_that_is_no_diagram_is_still_an_unread_file() {
    let r = with_diagram();
    r.write("app/.pile/diagrams/notes.md", "notes\n");
    r.commit("notes");
    let v = r.result(&["doctor"]);
    assert_eq!(v["total"]["notes"], 1, "{v}");
}

#[test]
fn each_rule_a_diagram_breaks_is_a_problem_at_its_line_and_column() {
    let r = with_diagram();
    r.write(
        "app/.pile/diagrams/deps.diagram",
        &deps().replace("  line app lib\n", "  line app lbi\n"),
    );
    let e = r.refused(&["doctor"], 1);
    assert_eq!(e["error"]["code"], "problems-found");
    let v = &e["result"];
    assert_eq!(problems(v), vec!["diagram-invalid"]);
    let f = &v["piles"][0]["problems"][0];
    assert_eq!(f["file"], ":/app/.pile/diagrams/deps.diagram");
    assert_eq!(
        (f["line"].as_u64(), f["column"].as_u64()),
        (Some(6), Some(3))
    );
    assert!(
        f["message"].as_str().unwrap().contains("key-unknown"),
        "{f}"
    );
    assert_eq!(f["fix"], "did you mean lib?");
}

#[test]
fn an_id_no_pile_has_is_a_problem() {
    let r = with_diagram();
    r.write(
        "app/.pile/diagrams/deps.diagram",
        &deps().replace(&id_of("lib"), &id_of("nobody")),
    );
    let e = r.refused(&["doctor"], 1);
    assert_eq!(problems(&e["result"]), vec!["diagram-no-such-pile"]);
    let f = &e["result"]["piles"][0]["problems"][0];
    assert!(
        f["fix"].as_str().unwrap().contains(lib_id().trim()),
        "the box's name is a pile's, so the fix says that pile's id: {f}"
    );
}

#[test]
fn a_box_named_otherwise_than_its_pile_is_a_problem() {
    let r = with_diagram();
    r.write(
        "app/.pile/diagrams/deps.diagram",
        &deps()
            .replace("box lib", "box library")
            .replace("app lib", "app library"),
    );
    let e = r.refused(&["doctor"], 1);
    let f = &e["result"]["piles"][0]["problems"][0];
    assert_eq!(f["code"], "diagram-name-differs");
    assert!(f["message"].as_str().unwrap().contains("named lib"), "{f}");
}

#[test]
fn a_box_stands_for_a_pile_by_pile_id_and_by_no_other_word() {
    let r = with_diagram();
    // A word the format does not take breaks a rule of the format.
    r.write(
        "app/.pile/diagrams/deps.diagram",
        &deps().replace(&lib_id(), " pile=\"@lib\""),
    );
    let e = r.refused(&["doctor"], 1);
    assert_eq!(problems(&e["result"]), vec!["diagram-invalid"]);
    let f = &e["result"]["piles"][0]["problems"][0];
    assert!(
        f["message"].as_str().unwrap().contains("property-unknown"),
        "{f}"
    );
    // A word under pile's name that pile does not read is unknown.
    r.write(
        "app/.pile/diagrams/deps.diagram",
        &deps().replace(&lib_id(), " pile:ref=\"@lib\""),
    );
    let e = r.refused(&["doctor"], 1);
    assert_eq!(problems(&e["result"]), vec!["diagram-meta-unknown"]);
}

#[test]
fn doctor_diagrams_reports_only_the_diagrams() {
    let r = with_diagram();
    r.write("app/.pile/intent.md", "");
    r.write(
        "lib/.pile/diagrams/broken.diagram",
        "diagram tree version=1 {\n  title \"Broken\"\n  desc \"No root.\"\n}\n",
    );
    let e = r.refused(&["doctor", "--diagrams"], 1);
    assert_eq!(e["error"]["code"], "problems-found");
    let v = &e["result"];
    let names: Vec<&str> = v["diagrams"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, vec!["deps", "broken"]);
    assert_eq!(v["diagrams"][0]["pile"]["name"], "app");
    assert_eq!(v["diagrams"][1]["problems"][0]["code"], "diagram-invalid");
    assert_eq!(
        v["total"]["problems"], 1,
        "the intent left empty is not a diagram's: {v}"
    );
    let out = r
        .answered(&[], &["doctor", "--diagrams", "--format", "text"])
        .stdout;
    contains!(out, "deps  :/app/.pile/diagrams/deps.diagram");
    contains!(out, "2 diagrams, 1 needing attention: 1 problem");
}

#[test]
fn doctor_diagrams_with_no_diagram_says_so_and_exits_0() {
    let r = Repo::new();
    r.declare(".", "top", "top");
    r.intent(".", "The repository.\n");
    r.commit("declare");
    let v = r.result(&["doctor", "--diagrams"]);
    assert_eq!(v["total"]["diagrams"], 0);
    contains!(
        r.stdout(&["doctor", "--diagrams", "--format", "text"]),
        "no diagram in any pile"
    );
}

#[test]
fn render_writes_a_page_by_default_named_after_the_diagram() {
    let r = with_diagram();
    let v = r.result(&["diagram", "render", "deps"]);
    assert_eq!(v["as"], "html");
    assert_eq!(v["out"], "deps.html");
    assert_eq!(v["pile"]["name"], "app");
    assert_eq!(v["path"], ":/app/.pile/diagrams/deps.diagram");
    assert!(r.read("deps.html").starts_with("<!DOCTYPE html>"));
    assert!(v["width"].as_i64().unwrap() > 0 && v["height"].as_i64().unwrap() > 0);
    assert!(v["duration_ms"].is_null());
}

#[test]
fn render_as_a_picture_and_as_an_animation() {
    let r = with_diagram();
    let v = r.result(&["diagram", "render", "--as", "png", "deps"]);
    assert_eq!(v["out"], "deps.png");
    let png = std::fs::read(r.path().join("deps.png")).unwrap();
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!(v["bytes"].as_u64().unwrap() as usize, png.len());
    let v = r.result(&["diagram", "render", "--as", "gif", "deps"]);
    let gif = std::fs::read(r.path().join("deps.gif")).unwrap();
    assert_eq!(&gif[..6], b"GIF89a");
    assert!(v["duration_ms"].as_u64().unwrap() > 0);
}

#[test]
fn without_as_the_ending_of_the_file_decides_and_as_wins_over_it() {
    let r = with_diagram();
    let v = r.result(&["diagram", "render", "-o", "out/deps.gif", "deps"]);
    assert_eq!(v["as"], "gif");
    assert_eq!(
        &std::fs::read(r.path().join("out/deps.gif")).unwrap()[..6],
        b"GIF89a"
    );
    let v = r.result(&[
        "diagram",
        "render",
        "--as",
        "png",
        "-o",
        "picture.gif",
        "deps",
    ]);
    assert_eq!(v["as"], "png");
    assert_eq!(
        &std::fs::read(r.path().join("picture.gif")).unwrap()[..4],
        b"\x89PNG"
    );
    let e = r.refused(&["diagram", "render", "-o", "deps.svg", "deps"], 2);
    assert_eq!(e["error"]["code"], "unknown-output");
    let e = r.refused(&["diagram", "render", "--as", "svg", "deps"], 2);
    assert_eq!(e["error"]["code"], "unknown-output");
}

#[test]
fn render_names_a_diagram_after_its_pile_or_by_its_file() {
    let r = with_diagram();
    r.write("lib/.pile/diagrams/deps.diagram", &deps());
    r.commit("a second deps");
    let e = r.refused(&["diagram", "render", "deps"], 1);
    assert_eq!(e["error"]["code"], "diagram-name-ambiguous");
    let message = e["error"]["message"].as_str().unwrap();
    assert!(
        message.contains("@app/deps") && message.contains("@lib/deps"),
        "{message}"
    );
    let v = r.result(&["diagram", "render", "@lib/deps"]);
    assert_eq!(v["path"], ":/lib/.pile/diagrams/deps.diagram");
    let v = r.result(&["diagram", "render", ":/app/.pile/diagrams/deps.diagram"]);
    assert_eq!(v["pile"]["name"], "app");
}

#[test]
fn render_refuses_a_name_no_pile_keeps_listing_those_there_are() {
    let r = with_diagram();
    let e = r.refused(&["diagram", "render", "flow"], 1);
    assert_eq!(e["error"]["code"], "no-such-diagram");
    assert!(
        e["error"]["message"]
            .as_str()
            .unwrap()
            .contains("the diagrams are deps"),
        "{e}"
    );
}

#[test]
fn render_refuses_a_diagram_that_breaks_a_rule_and_points_at_doctor() {
    let r = with_diagram();
    r.write(
        "app/.pile/diagrams/deps.diagram",
        &deps().replace(&id_of("lib"), &id_of("nobody")),
    );
    let e = r.refused(&["diagram", "render", "deps"], 1);
    assert_eq!(e["error"]["code"], "diagram-invalid");
    assert_eq!(e["next"][0]["command"], "pile doctor --diagrams");
    assert!(!r.path().join("deps.html").exists(), "nothing is written");
}

#[test]
fn diagram_alone_says_what_it_takes() {
    let r = with_diagram();
    let e = r.refused(&["diagram"], 2);
    assert_eq!(e["error"]["code"], "usage");
}

/// The repository of [`with_diagram`] with three diagrams more, and a branch
/// that changes them each a way: `deps` shows @lib, whose code changed;
/// `flow` is edited; `gone` is removed; `new` is added; and `quiet` shows
/// only @app, whose code did not change.
fn with_change() -> Repo {
    let r = with_diagram();
    r.write("app/.pile/diagrams/flow.diagram", &deps());
    r.write("app/.pile/diagrams/gone.diagram", &deps());
    r.write(
        "app/.pile/diagrams/quiet.diagram",
        &deps().replace(&lib_id(), ""),
    );
    r.write("lib/code.rs", "one\n");
    r.commit("diagrams");
    r.git(&["switch", "-q", "-c", "feature"]);
    r.write("lib/code.rs", "two\n");
    r.write(
        "app/.pile/diagrams/flow.diagram",
        &deps().replace(
            "  line app lib",
            "  box db \"db\"\n  line app lib\n  line lib db",
        ),
    );
    std::fs::remove_file(r.path().join("app/.pile/diagrams/gone.diagram")).unwrap();
    r.write("app/.pile/diagrams/new.diagram", &deps());
    r.commit("change");
    r
}

/// Each diagram's name and how it changed, as pile diagram list gives them.
fn changes(v: &serde_json::Value) -> Vec<(String, serde_json::Value)> {
    v["diagrams"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| (d["name"].as_str().unwrap().to_string(), d["change"].clone()))
        .collect()
}

#[test]
fn list_names_every_diagram_with_its_pile_and_file() {
    let r = with_diagram();
    let v = r.result(&["diagram", "list"]);
    assert_eq!(v["total"]["diagrams"], 1, "{v}");
    let d = &v["diagrams"][0];
    assert_eq!(d["name"], "deps");
    assert_eq!(d["handle"], "deps");
    assert_eq!(d["pile"]["name"], "app");
    assert_eq!(d["path"], ":/app/.pile/diagrams/deps.diagram");
    assert!(
        d.get("change").is_none(),
        "without --since nothing is said of a change: {d}"
    );
}

#[test]
fn list_since_says_how_a_change_touches_each_diagram() {
    let r = with_change();
    let v = r.result(&["diagram", "list", "--since", "main..."]);
    let found = changes(&v);
    let word = |name: &str| found.iter().find(|(n, _)| n == name).unwrap().1.clone();
    assert_eq!(word("deps"), "piles", "{v}");
    assert_eq!(word("flow"), "edited", "{v}");
    assert_eq!(word("gone"), "removed", "{v}");
    assert_eq!(word("new"), "added", "{v}");
    assert_eq!(word("quiet"), serde_json::Value::Null, "{v}");
    let deps = v["diagrams"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["name"] == "deps")
        .unwrap();
    assert_eq!(
        deps["piles"],
        serde_json::json!(["@lib"]),
        "only the pile whose code changed, not the one whose diagrams did"
    );
    assert_eq!(v["total"]["changed"], 4);
    assert_eq!(v["since"]["name"], "main...");
}

#[test]
fn list_since_counts_the_working_copy_from_a_plain_revision() {
    let r = with_diagram();
    r.write("lib/code.rs", "one\n");
    r.commit("code");
    // A change not yet committed counts; an untracked file, as in pile
    // gitdiff, does not.
    r.write("lib/code.rs", "two\n");
    let v = r.result(&["diagram", "list", "--since", "HEAD"]);
    assert_eq!(changes(&v)[0].1, "piles", "{v}");
}

#[test]
fn render_since_draws_an_edited_diagram_as_its_two_versions() {
    let r = with_change();
    let v = r.result(&[
        "diagram", "render", "--since", "main...", "--as", "gif", "flow",
    ]);
    assert_eq!(v["change"], "edited");
    assert!(
        v["duration_ms"].as_u64().unwrap() > 0,
        "the first becoming the second"
    );
    assert_eq!(
        &std::fs::read(r.path().join("flow.gif")).unwrap()[..6],
        b"GIF89a"
    );
    let v = r.result(&[
        "diagram", "render", "--since", "main...", "--as", "png", "flow",
    ]);
    assert_eq!(v["duration_ms"], serde_json::Value::Null);
    r.result(&["diagram", "render", "--since", "main...", "flow"]);
    let page = r.read("flow.html");
    assert!(
        page.contains("data-added=\"2\""),
        "the db box and the line to it are marked"
    );
}

#[test]
fn render_since_marks_the_piles_a_change_touched_and_is_still() {
    let r = with_change();
    let v = r.result(&["diagram", "render", "--since", "main...", "deps"]);
    assert_eq!(v["change"], "piles");
    assert_eq!(v["piles"], serde_json::json!(["@lib"]));
    assert!(r.read("deps.html").contains("data-changed=\"1\""));
    let v = r.result(&[
        "diagram", "render", "--since", "main...", "--as", "png", "deps",
    ]);
    assert_eq!(
        &std::fs::read(r.path().join("deps.png")).unwrap()[..4],
        b"\x89PNG"
    );
    assert_eq!(v["as"], "png");
    let e = r.refused(
        &[
            "diagram", "render", "--since", "main...", "--as", "gif", "deps",
        ],
        2,
    );
    assert_eq!(e["error"]["code"], "diagram-still");
}

#[test]
fn render_since_draws_an_added_diagram_as_it_is_and_refuses_a_removed_one() {
    let r = with_change();
    let v = r.result(&[
        "diagram", "render", "--since", "main...", "--as", "gif", "new",
    ]);
    assert_eq!(v["change"], "added");
    assert!(v["duration_ms"].as_u64().unwrap() > 0, "the reveal");
    let e = r.refused(&["diagram", "render", "--since", "main...", "gone"], 1);
    assert_eq!(e["error"]["code"], "no-such-diagram");
    assert!(
        e["error"]["message"].as_str().unwrap().contains("removed"),
        "{e}"
    );
}

#[test]
fn render_since_refuses_an_edited_diagram_whose_earlier_version_does_not_read() {
    let r = with_diagram();
    r.write("app/.pile/diagrams/flow.diagram", "not a diagram {");
    r.commit("broken");
    r.write("app/.pile/diagrams/flow.diagram", &deps());
    let e = r.refused(&["diagram", "render", "--since", "HEAD", "flow"], 1);
    assert_eq!(e["error"]["code"], "diagram-not-comparable");
    // So does one whose earlier version says a word the format does not
    // take: it is refused, and never drawn as though nothing had changed.
    r.write(
        "app/.pile/diagrams/flow.diagram",
        &deps().replace(&lib_id(), " pile=\"@lib\""),
    );
    r.commit("a word that is not taken");
    r.write("app/.pile/diagrams/flow.diagram", &deps());
    let e = r.refused(&["diagram", "render", "--since", "HEAD", "flow"], 1);
    assert_eq!(e["error"]["code"], "diagram-not-comparable");
    assert!(
        e["error"]["message"]
            .as_str()
            .unwrap()
            .contains("its file there breaks a rule of its format"),
        "{e}"
    );
    assert_eq!(e["next"][0]["command"], "pile diagram render flow");
    assert!(!r.path().join("flow.html").exists(), "nothing is written");
}

#[test]
fn since_refuses_a_revision_there_is_not() {
    let r = with_diagram();
    let e = r.refused(&["diagram", "list", "--since", "nowhere"], 2);
    assert_eq!(e["error"]["code"], "unknown-revision");
    let e = r.refused(&["diagram", "render", "--since", "a..b", "deps"], 2);
    assert_eq!(e["error"]["code"], "usage");
}

/// A diagram that reads, written in an order that makes two lines meet:
/// lines from posts and from auth meet on their way to db and cache, and
/// either tier in the other order keeps them apart.
const SERVICES: &str = r#"diagram architecture version=1 {
  title "How the blog's parts talk to one another"
  desc "The pages ask the posts and the auth services, which keep their data in the database."
  flow right
  box ui "blog-ui"
  box posts "posts" focal=#true
  box auth "auth"
  box db "db" as=store
  box cache "cache" as=store
  tier ui
  tier posts auth
  tier db cache
  line ui posts label="posts"
  line ui auth label="sign in"
  line posts db label="read"
  line posts cache label="hot posts"
  line auth db label="sessions"
}
"#;

#[test]
fn an_order_that_makes_lines_meet_is_hinted_as_a_note_and_breaks_nothing() {
    let r = with_diagram();
    r.write("app/.pile/diagrams/services.diagram", SERVICES);
    let file = ":/app/.pile/diagrams/services.diagram";

    // doctor exits 0, and each hint is a note at the line of its tier.
    let v = r.result(&["doctor"]);
    assert_eq!(v["total"]["problems"], 0, "{v}");
    assert_eq!(v["total"]["notes"], 2, "{v}");
    assert_eq!(v["piles"][0]["problems"], serde_json::json!([]));
    let notes = v["piles"][0]["notes"].as_array().unwrap();
    for (note, line, fix) in [
        (
            &notes[0],
            11,
            "write `tier auth posts`, and they meet nowhere",
        ),
        (
            &notes[1],
            12,
            "write `tier cache db`, and they meet nowhere",
        ),
    ] {
        assert_eq!(note["code"], "diagram-hint");
        assert_eq!(note["file"], file);
        assert_eq!(
            (note["line"].as_u64(), note["column"].as_u64()),
            (Some(line), Some(3))
        );
        // The message is the library's, and ends with the library's code.
        let message = note["message"].as_str().unwrap();
        assert!(message.starts_with("in this order, lines meet "), "{note}");
        assert!(message.ends_with(" (tier-order-crosses)"), "{note}");
        assert_eq!(note["fix"], fix);
    }

    // doctor --diagrams says the same, and a diagram with no such choice
    // has no hint.
    let v = r.result(&["doctor", "--diagrams"]);
    assert_eq!(v["total"]["problems"], 0, "{v}");
    assert_eq!(v["total"]["needing_attention"], 0, "{v}");
    assert_eq!(v["total"]["notes"], 2, "{v}");
    assert_eq!(v["diagrams"][0]["name"], "deps");
    assert_eq!(v["diagrams"][0]["notes"], serde_json::json!([]));
    assert_eq!(v["diagrams"][1]["notes"][1]["code"], "diagram-hint");
    let text = r.stdout(&["doctor", "--diagrams", "--format", "text"]);
    contains!(
        text,
        &format!("note      {file}:12:3: in this order, lines meet ")
    );
    contains!(
        text,
        "(tier-order-crosses). Write `tier cache db`, and they meet nowhere"
    );
    contains!(text, "2 diagrams, nothing wrong: 2 notes");

    // A hint stops nothing: the diagram is drawn as written.
    let v = r.result(&["diagram", "render", "services"]);
    assert_eq!(v["out"], "services.html");
    assert!(r.read("services.html").starts_with("<!DOCTYPE html>"));

    // A hint needs no graph: it is given while a config does not read.
    r.write(
        "lib/.pile/config",
        "kind = gitpile\nversion = 1\nid = nonsense\n",
    );
    let e = r.refused(&["doctor"], 1);
    assert_eq!(e["result"]["total"]["notes"], 2, "{e}");
    r.git(&["checkout", "-q", "lib/.pile/config"]);

    // Written as one hint says, nothing meets, and neither hint is left.
    r.write(
        "app/.pile/diagrams/services.diagram",
        &SERVICES.replace("tier db cache", "tier cache db"),
    );
    let v = r.result(&["doctor"]);
    assert_eq!(v["total"]["notes"], 0, "{v}");
}

#[test]
fn render_as_mermaid_answers_with_it_and_writes_no_file_unless_asked() {
    let r = with_diagram();
    let v = r.result(&["diagram", "render", "--as", "mermaid", "deps"]);
    assert_eq!(v["as"], "mermaid");
    assert!(v["out"].is_null(), "no file: {v}");
    assert!(v["width"].is_null() && v["height"].is_null());
    let text = v["mermaid"].as_str().unwrap();
    assert!(text.starts_with("flowchart TB\n"), "{text}");
    assert!(
        text.contains("Drawn from :/app/.pile/diagrams/deps.diagram"),
        "{text}"
    );
    assert_eq!(v["marks"], serde_json::json!([]));
    assert_eq!(v["legend"], "");
    assert_eq!(v["dropped"], serde_json::json!(["focal"]), "lib is focal");
    assert!(!r.path().join("deps.mermaid").exists());
    assert!(!r.path().join("deps.html").exists());
    // In text, the answer is the Mermaid itself, to paste.
    let out = r.stdout(&[
        "diagram", "render", "--as", "mermaid", "--format", "text", "deps",
    ]);
    assert_eq!(out, text);
    // -o writes it, and .mmd and .mermaid say Mermaid without --as.
    let v = r.result(&["diagram", "render", "-o", "out/deps.mmd", "deps"]);
    assert_eq!(v["as"], "mermaid");
    assert_eq!(v["out"], "out/deps.mmd");
    assert_eq!(r.read("out/deps.mmd"), text);
    let v = r.result(&["diagram", "render", "-o", "deps.mermaid", "deps"]);
    assert_eq!(v["as"], "mermaid");
}

#[test]
fn render_as_mermaid_in_markdown_is_a_block_to_paste_with_what_its_marks_mean() {
    let r = with_change();
    let md = r.stdout(&[
        "diagram", "render", "--as", "mermaid", "--since", "main...", "--format", "markdown",
        "flow",
    ]);
    assert!(
        md.starts_with("`:/app/.pile/diagrams/flow.diagram`\n\n```mermaid\nflowchart TB\n"),
        "{md}"
    );
    assert!(md.contains("\n```\n\n_+ added_\n"), "{md}");
    // A legend that starts with ~ escapes it, or it is no italics.
    let md = r.stdout(&[
        "diagram", "render", "--as", "mermaid", "--since", "main...", "--format", "markdown",
        "deps",
    ]);
    assert!(
        md.ends_with("\n_\\~ stands for what this change touched_\n"),
        "{md}"
    );
    // A command that answers no Markdown still refuses it.
    let a = r.answered(&[], &["diagram", "list", "--format", "markdown"]);
    assert_eq!(a.code, 2, "{}", a.stderr);
}

#[test]
fn render_since_as_mermaid_marks_an_edited_diagram_and_one_a_change_touched() {
    let r = with_change();
    let v = r.result(&[
        "diagram", "render", "--since", "main...", "--as", "mermaid", "flow",
    ]);
    assert_eq!(v["change"], "edited");
    assert_eq!(v["marks"], serde_json::json!(["added"]));
    let text = v["mermaid"].as_str().unwrap();
    assert!(
        text.contains("\"+ db\""),
        "the db box is marked added: {text}"
    );
    assert!(text.contains("|\"+\"|"), "and the line to it: {text}");
    // A diagram shown for a pile the change touched is marked, and its
    // legend says so: it is still, but Mermaid is still too.
    let v = r.result(&[
        "diagram", "render", "--since", "main...", "--as", "mermaid", "deps",
    ]);
    assert_eq!(v["change"], "piles");
    assert_eq!(v["marks"], serde_json::json!(["changed"]));
    assert_eq!(v["legend"], "~ stands for what this change touched");
    assert!(v["mermaid"].as_str().unwrap().contains("\"~ lib\""), "{v}");
}
