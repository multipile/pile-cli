//! `pile impact`: a change's blast radius on each measure, which is the
//! highest level among the piles it touches.

use serde_json::json;

use crate::harness::*;

/// Two measures a pile may carry, `reach` and `sensitivity`, and two
/// declared properties that are no measure of a pile's: `audience`, whose
/// values are one-of, and `trust`, whose levels are an external's.
const TYPES: &str = r#"version = "gitpile/1"

[[node-types]]
name = "external"

[[properties]]
name = "sensitivity"
on = ["pile"]
title = "how careful a change has to be"
levels = [
  { name = "low", means = "drafts and experiments" },
  { name = "high", means = "what reaches whoever uses what is built here" },
  { name = "critical", means = "what signs a release" },
]

[[properties]]
name = "reach"
on = ["pile", "external"]
levels = [
  { name = "team", means = "only the people working here see it" },
  { name = "public", means = "anybody can read it" },
]

[[properties]]
name = "audience"
on = ["pile"]
one-of = [
  { name = "users", means = "whoever installs what is built here" },
]

[[properties]]
name = "trust"
on = ["external"]
levels = [
  { name = "ours", means = "we run it" },
  { name = "theirs", means = "somebody else runs it" },
]
"#;

/// A `[pile]` table that gives these values.
fn gives(values: &[(&str, &str)]) -> String {
    let mut out = String::from("version = \"gitpile/1\"\n\n[pile]\n");
    for (key, value) in values {
        out.push_str(&format!("{key} = \"{value}\"\n"));
    }
    out
}

/// An aux pile at `/words` (@words), with these declarations.
fn words(r: &Repo, types: &str) {
    r.write(
        "words/.pile/config",
        &format!(
            "kind = auxiliary-gitpile\nversion = 1\nid = {}\nname = words\n",
            id_of("f")
        ),
    );
    r.write("words/.pile/types.toml", types);
}

/// `/` (@top), `/release` (@release), `/site` (@site), `/notes` (@notes),
/// `/docs` (@docs) and the aux pile `/words`, with [`TYPES`]. @release
/// stands at critical, @site at high and public, @notes at low and team,
/// and @docs and @top give no level. Committed on main, and a branch `work`
/// is checked out where main is.
fn measured() -> Repo {
    let r = Repo::new();
    r.declare(".", "a", "top");
    r.declare("release", "b", "release");
    r.declare("site", "c", "site");
    r.declare("notes", "d", "notes");
    r.declare("docs", "e", "docs");
    words(&r, TYPES);
    r.write(
        "release/.pile/pile.toml",
        &gives(&[("sensitivity", "critical"), ("audience", "users")]),
    );
    r.write(
        "site/.pile/pile.toml",
        &gives(&[("sensitivity", "high"), ("reach", "public")]),
    );
    r.write(
        "notes/.pile/pile.toml",
        &gives(&[("sensitivity", "low"), ("reach", "team")]),
    );
    for pile in ["release", "site", "notes", "docs"] {
        r.write(&format!("{pile}/file"), "as it was\n");
    }
    r.commit("lay out");
    r.git(&["switch", "-q", "-c", "work"]);
    r
}

/// Changes the file of each of these piles, and commits.
fn touch(r: &Repo, piles: &[&str]) {
    for pile in piles {
        r.write(&format!("{pile}/file"), "changed\n");
    }
    r.commit("work");
}

fn head(r: &Repo) -> String {
    r.git(&["rev-parse", "HEAD"]).trim().to_string()
}

#[test]
fn each_measure_gives_its_blast_radius_first_then_each_touched_pile_highest_first() {
    let r = measured();
    let parted = head(&r);
    touch(&r, &["docs", "notes", "release", "site"]);
    let now = head(&r);
    assert_eq!(
        r.stdout(&["impact", "main...HEAD"]),
        format!(
            "from  {}  where HEAD left main\n\
             to    {}  HEAD\n\n\
             reach  team < public\n   \
             blast radius  public  anybody can read it\n   \
             public        @site  :/site  cccccccc    anybody can read it\n   \
             team          @notes  :/notes  dddddddd  only the people working here see it\n   \
             unknown       @docs  :/docs  eeeeeeee\n   \
             unknown       @release  :/release  bbbbbbbb\n\n\
             sensitivity  low < high < critical  how careful a change has to be\n   \
             blast radius  critical  what signs a release\n   \
             critical      @release  :/release  bbbbbbbb  what signs a release\n   \
             high          @site  :/site  cccccccc        what reaches whoever uses what is built here\n   \
             low           @notes  :/notes  dddddddd      drafts and experiments\n   \
             unknown       @docs  :/docs  eeeeeeee\n\n\
             4 of 6 piles changed\n",
            &parted[..8],
            &now[..8]
        )
    );
}

#[test]
fn a_program_reads_the_blast_radius_of_one_measure_without_walking_the_piles() {
    let r = measured();
    let parted = head(&r);
    touch(&r, &["docs", "notes", "site"]);
    let now = head(&r);
    let a = r.answered(&[], &["impact", "main...HEAD", "--format", "json"]);
    assert_eq!(a.code, 0);
    let envelope = a.json();
    assert_eq!(envelope["ok"], true);
    assert_eq!(envelope["command"], "pile impact main...HEAD --format json");
    assert_eq!(
        envelope["next"],
        json!([{
            "command": "pile gitdiff main...HEAD",
            "why": "lists the paths the change touched, by pile",
        }])
    );
    let v = &envelope["result"];
    assert_eq!(v["from"], json!({"name": "main", "revision": parted}));
    assert_eq!(v["merge_base"], json!(parted));
    assert_eq!(v["to"], json!({"name": "HEAD", "revision": now}));
    // Each measure by its name, in the order of their names. A one-of
    // property, and one whose levels a pile cannot carry, are no measure.
    let names: Vec<&String> = v["measures"].as_object().unwrap().keys().collect();
    assert_eq!(names, ["reach", "sensitivity"]);
    assert_eq!(
        v["measures"]["sensitivity"]["blast_radius"],
        json!({
            "name": "high",
            "rank": 2,
            "means": "what reaches whoever uses what is built here",
        })
    );
    assert_eq!(v["measures"]["reach"]["blast_radius"]["name"], "public");
    let high = json!({
        "name": "high",
        "rank": 2,
        "means": "what reaches whoever uses what is built here",
    });
    let low = json!({"name": "low", "rank": 1, "means": "drafts and experiments"});
    assert_eq!(
        v["measures"]["sensitivity"],
        json!({
            "fallback": null,
            "title": "how careful a change has to be",
            "blast_radius": {
                "name": "high",
                "rank": 2,
                "means": "what reaches whoever uses what is built here",
            },
            "levels": [
                {"name": "low", "rank": 1, "means": "drafts and experiments"},
                {
                    "name": "high",
                    "rank": 2,
                    "means": "what reaches whoever uses what is built here",
                },
                {"name": "critical", "rank": 3, "means": "what signs a release"},
            ],
            "piles": [
                {
                    "name": "site",
                    "path": ":/site",
                    "id": id_of("c"),
                    "level": high,
                    "from": high,
                    "to": high,
                    "rewritten": false,
                    "removed": false,
                },
                {
                    "name": "notes",
                    "path": ":/notes",
                    "id": id_of("d"),
                    "level": low,
                    "from": low,
                    "to": low,
                    "rewritten": false,
                    "removed": false,
                },
                {
                    "name": "docs",
                    "path": ":/docs",
                    "id": id_of("e"),
                    "level": null,
                    "from": null,
                    "to": null,
                    "rewritten": false,
                    "removed": false,
                },
            ],
        })
    );
    assert_eq!(v["measures"]["reach"]["title"], json!(null));
    assert_eq!(v["in_no_pile"], json!([]));
    // Nothing went unread, and the text has no notice.
    assert_eq!(v["unread"], json!([]));
    assert_eq!(v["measures"]["reach"]["fallback"], json!(null));
    let text = r.stdout(&["impact", "main...HEAD"]);
    assert!(!text.contains("not read"), "{text}");
    assert!(!text.contains("first side"), "{text}");
    assert!(!text.contains("pile doctor"), "{text}");
    assert_eq!(
        v["total"],
        json!({
            "piles": 6,
            "changed": 3,
            "removed": 0,
            "measures": 2,
            "unread": 0,
            "in_no_pile": 0,
        })
    );
}

#[test]
fn a_pile_that_gives_no_level_is_unknown_and_nothing_complains() {
    let r = measured();
    touch(&r, &["docs", "notes"]);
    let a = r.answered(&[], &["impact", "main..."]);
    assert_eq!(a.code, 0);
    assert_eq!(a.stderr, "");
    contains!(
        a.stdout,
        "   blast radius  low  drafts and experiments\n",
        "   low           @notes  :/notes  dddddddd  drafts and experiments\n",
        "   unknown       @docs  :/docs  eeeeeeee\n"
    );
    // doctor has no finding for a level that is not given.
    let d = r.answered(&[], &["doctor", "--format", "text"]);
    assert!(
        !d.stdout.contains("sensitivity") && !d.stdout.contains("reach"),
        "{}",
        d.stdout
    );
}

#[test]
fn when_every_touched_pile_is_unknown_the_blast_radius_is_unknown() {
    let r = measured();
    touch(&r, &["docs"]);
    r.write("README", "the top pile changes too\n");
    r.commit("readme");
    contains!(
        r.stdout(&["impact", "main..."]),
        "sensitivity  low < high < critical  how careful a change has to be\n   \
         blast radius  unknown  no pile the change touched gives a level\n   \
         unknown       @top  :/  aaaaaaaa\n   \
         unknown       @docs  :/docs  eeeeeeee\n",
        "2 of 6 piles changed\n"
    );
    let v = r.result(&["impact", "main..."]);
    assert_eq!(v["measures"]["sensitivity"]["blast_radius"], json!(null));
    assert_eq!(v["measures"]["reach"]["blast_radius"], json!(null));
    let docs = &v["measures"]["sensitivity"]["piles"][1];
    assert_eq!(docs["name"], "docs");
    assert_eq!(docs["level"], json!(null));
}

#[test]
fn with_no_measure_declared_it_says_so_names_the_page_and_exits_0() {
    let r = Repo::new();
    r.declare(".", "a", "top");
    r.declare("lib", "b", "lib");
    // A one-of property is declared, and no measure.
    words(
        &r,
        "version = \"gitpile/1\"\n\n[[properties]]\nname = \"audience\"\non = [\"pile\"]\n\
         one-of = [{ name = \"users\", means = \"whoever installs it\" }]\n",
    );
    r.write("lib/file", "as it was\n");
    r.commit("lay out");
    r.git(&["switch", "-q", "-c", "work"]);
    touch(&r, &["lib"]);
    let a = r.answered(&[], &["impact", "main..."]);
    assert_eq!(a.code, 0);
    contains!(
        a.stdout,
        "\nno measure is declared, so the change has no blast radius\n  \
         pile guide properties  says how an aux pile declares a measure\n",
        "1 of 3 piles changed\n"
    );
    let a = r.answered(&[], &["impact", "main...", "--format", "json"]);
    assert_eq!(a.code, 0);
    let envelope = a.json();
    assert_eq!(envelope["result"]["measures"], json!({}));
    assert_eq!(envelope["result"]["total"]["measures"], 0);
    assert_eq!(
        envelope["next"][0],
        json!({
            "command": "pile guide properties",
            "why": "says how an aux pile declares a measure",
        })
    );
}

#[test]
fn a_path_in_no_pile_is_said_and_has_no_level() {
    let r = Repo::new();
    r.declare("release", "b", "release");
    words(&r, TYPES);
    r.write(
        "release/.pile/pile.toml",
        &gives(&[("sensitivity", "critical")]),
    );
    r.commit("lay out");
    r.git(&["switch", "-q", "-c", "work"]);
    r.write("stray", "s\n");
    r.commit("stray");
    // Only a path in no pile changed, so no pile did.
    contains!(
        r.stdout(&["impact", "main..."]),
        "\nno pile changed\n\nin no pile\n   A  :/stray\n\n\
         0 of 2 piles changed, 1 path in no pile\n"
    );
    let v = r.result(&["impact", "main..."]);
    assert_eq!(v["in_no_pile"][0]["path"], ":/stray");
    assert_eq!(v["in_no_pile"][0]["state"], "A");
    assert_eq!(v["measures"]["sensitivity"]["blast_radius"], json!(null));
    assert_eq!(v["measures"]["sensitivity"]["piles"], json!([]));

    // Beside a touched pile, it is listed after the measures, and the blast
    // radius is the pile's.
    r.write("release/sign", "x\n");
    r.commit("sign");
    contains!(
        r.stdout(&["impact", "main..."]),
        "   blast radius  critical  what signs a release\n",
        "\nin no pile\n   A  :/stray\n\n1 of 2 piles changed, 1 path in no pile\n"
    );
}

#[test]
fn when_no_pile_changed_it_says_so() {
    let r = measured();
    let out = r.stdout(&["impact", "main...HEAD"]);
    contains!(out, "\nno pile changed\n\n0 of 6 piles changed\n");
    assert!(!out.contains("blast radius"), "{out}");
    let a = r.answered(&[], &["impact", "main...HEAD", "--format", "json"]);
    let envelope = a.json();
    assert_eq!(envelope["result"]["total"]["changed"], 0);
    assert_eq!(
        envelope["result"]["measures"]["sensitivity"]["blast_radius"],
        json!(null)
    );
    assert_eq!(envelope["next"], json!([]));
}

#[test]
fn a_pile_the_change_adds_is_touched_at_the_level_it_gives() {
    let r = measured();
    r.declare("deploy", "9", "deploy");
    r.write(
        "deploy/.pile/pile.toml",
        &gives(&[("sensitivity", "critical")]),
    );
    r.write("deploy/run", "x\n");
    r.commit("a new pile");
    contains!(
        r.stdout(&["impact", "main..."]),
        "   blast radius  critical  what signs a release\n   \
         critical      @deploy  :/deploy  99999999  what signs a release\n",
        "1 of 7 piles changed\n"
    );
}

#[test]
fn a_pile_the_change_removes_counts_at_the_level_it_had() {
    let r = measured();
    r.git(&["rm", "-rq", "release"]);
    r.commit("the release pile is gone");
    // @release stood at critical. The second side declares no such pile, so
    // its paths are in @top, which gives no level. It still counts.
    assert_eq!(
        r.stdout(&["impact", "main..."])
            .split_once("\n\n")
            .unwrap()
            .1,
        "reach  team < public\n   \
         blast radius  unknown  no pile the change touched gives a level\n   \
         unknown       @top  :/  aaaaaaaa\n   \
         unknown       @release  :/release  bbbbbbbb  (the change removed it)\n\n\
         sensitivity  low < high < critical  how careful a change has to be\n   \
         blast radius  critical  what signs a release\n   \
         critical      @release  :/release  bbbbbbbb  what signs a release  (the change removed it)\n   \
         unknown       @top  :/  aaaaaaaa\n\n\
         1 of 5 piles changed, 1 removed\n"
    );
    let v = r.result(&["impact", "main..."]);
    let critical = json!({"name": "critical", "rank": 3, "means": "what signs a release"});
    assert_eq!(v["measures"]["sensitivity"]["blast_radius"], critical);
    assert_eq!(
        v["measures"]["sensitivity"]["piles"][0],
        json!({
            "name": "release",
            "path": ":/release",
            "id": id_of("b"),
            "level": critical,
            "from": critical,
            "to": null,
            "rewritten": false,
            "removed": true,
        })
    );
    assert_eq!(v["total"]["changed"], 1);
    assert_eq!(v["total"]["removed"], 1);
    // Read the other way round, the change adds the pile.
    let v = r.result(&["impact", "HEAD", "main"]);
    let release = &v["measures"]["sensitivity"]["piles"][0];
    assert_eq!(release["level"], critical);
    assert_eq!(release["from"], json!(null));
    assert_eq!(release["rewritten"], false);
    assert_eq!(release["removed"], false);
    assert_eq!(v["total"]["removed"], 0);
}

#[test]
fn a_change_cannot_lower_its_own_blast_radius() {
    let r = measured();
    // The change itself moves @release from critical to low, and takes the
    // level @site gave away.
    r.write("release/.pile/pile.toml", &gives(&[("sensitivity", "low")]));
    r.write("site/.pile/pile.toml", &gives(&[("reach", "public")]));
    r.commit("nothing here is critical any more");
    let out = r.stdout(&["impact", "main...HEAD"]);
    contains!(
        out,
        "   blast radius  critical  what signs a release\n   \
         critical      @release  :/release  bbbbbbbb  what signs a release  \
         (the change rewrote it from critical to low)\n   \
         high          @site  :/site  cccccccc        what reaches whoever uses what is built here  \
         (the change rewrote it from high to unknown)\n",
        "2 of 6 piles changed\n"
    );
    let v = r.result(&["impact", "main...HEAD"]);
    let release = &v["measures"]["sensitivity"]["piles"][0];
    assert_eq!(release["level"]["name"], "critical");
    assert_eq!(release["from"]["name"], "critical");
    assert_eq!(release["to"]["name"], "low");
    assert_eq!(release["rewritten"], true);
    let site = &v["measures"]["sensitivity"]["piles"][1];
    assert_eq!(site["level"]["name"], "high");
    assert_eq!(site["to"], json!(null));
    assert_eq!(site["rewritten"], true);
    // On reach, the change rewrote neither.
    let reach = &v["measures"]["reach"]["piles"];
    assert_eq!(reach[0]["name"], "site");
    assert_eq!(reach[0]["rewritten"], false);
    assert_eq!(reach[1]["rewritten"], false);

    // Read the other way round, the change raises them: the higher of the
    // two sides is the same level.
    contains!(
        r.stdout(&["impact", "HEAD", "main"]),
        "   blast radius  critical  what signs a release\n",
        "(the change rewrote it from low to critical)\n",
        "(the change rewrote it from unknown to high)\n"
    );

    // Against the working copy, the first side is HEAD.
    r.write("notes/.pile/pile.toml", &gives(&[("sensitivity", "high")]));
    let v = r.result(&["impact"]);
    assert_eq!(v["to"], json!(null));
    assert_eq!(v["measures"]["sensitivity"]["blast_radius"]["name"], "high");
    // @notes stood at team, and the working copy gives no reach.
    assert_eq!(v["measures"]["reach"]["blast_radius"]["name"], "team");
    assert_eq!(v["measures"]["reach"]["piles"][0]["rewritten"], true);
}

#[test]
fn a_level_of_the_first_side_that_is_no_level_now_is_named_and_not_counted() {
    let r = measured();
    // The change renames critical to severe, and @site is a pile no more.
    words(&r, &TYPES.replace("critical", "severe"));
    r.write("release/.pile/pile.toml", &gives(&[("sensitivity", "low")]));
    r.git(&["rm", "-rq", "site/.pile"]);
    r.write("docs/.pile/pile.toml", &gives(&[("sensitivity", "severe")]));
    r.commit("critical is severe now");
    let out = r.stdout(&["impact", "main...HEAD"]);
    contains!(
        out,
        "sensitivity  low < high < severe  how careful a change has to be\n   \
         blast radius  severe  what signs a release\n   \
         severe        @docs  :/docs  eeeeeeee        what signs a release  \
         (the change rewrote it from unknown to severe)\n   \
         high          @site  :/site  cccccccc        what reaches whoever uses what is built here  \
         (the change removed it)\n   \
         low           @release  :/release  bbbbbbbb  drafts and experiments  \
         (the change rewrote it from critical (no level of sensitivity) to low)\n"
    );
    let v = r.result(&["impact", "main...HEAD"]);
    let release = &v["measures"]["sensitivity"]["piles"][2];
    assert_eq!(release["level"]["name"], "low");
    assert_eq!(
        release["from"],
        json!({"name": "critical", "rank": null, "means": null})
    );
    assert_eq!(release["rewritten"], true);

    // A pile the change removes, whose level is no level now.
    r.git(&["rm", "-rq", "release"]);
    r.commit("and the release pile is gone");
    contains!(
        r.stdout(&["impact", "main...HEAD"]),
        "   unknown       @release  :/release  bbbbbbbb  \
         (the change removed it, at critical (no level of sensitivity))\n"
    );
}

/// [`TYPES`] with `means` dropped from one level of `sensitivity`, so its
/// table has a finding and declares nothing.
fn broken() -> String {
    let whole = r#"{ name = "high", means = "what reaches whoever uses what is built here" }"#;
    assert!(TYPES.contains(whole));
    TYPES.replace(whole, r#"{ name = "high" }"#)
}

#[test]
fn a_measure_whose_table_the_change_breaks_is_answered_as_the_first_side_declares_it() {
    let r = measured();
    // The change touches @release, which stands at critical, calls @site
    // low, and breaks the table of the measure it is read by.
    words(&r, &broken());
    r.write("release/file", "changed\n");
    r.write(
        "site/.pile/pile.toml",
        &gives(&[("sensitivity", "low"), ("reach", "public")]),
    );
    r.commit("sensitivity has a level that means nothing");
    let a = r.answered(&[], &["impact", "main...HEAD", "--format", "text"]);
    assert_eq!(a.code, 0);
    assert!(!a.stdout.contains("no measure is declared"), "{}", a.stdout);
    contains!(
        a.stdout,
        "sensitivity  low < high < critical  how careful a change has to be\n   \
         its table is not read at the second side, and pile doctor says why: \
         answered as the first side declares it\n   \
         blast radius  critical  what signs a release\n   \
         critical      @release  :/release  bbbbbbbb  what signs a release\n   \
         high          @site  :/site  cccccccc        what reaches whoever uses what is built here  \
         (the change rewrote it from high to low)\n   \
         unknown       @words  :/words  ffffffff\n",
        // A measure the second side still declares is answered by it.
        "reach  team < public\n   blast radius  public  anybody can read it\n"
    );
    let a = r.answered(&[], &["impact", "main...HEAD", "--format", "json"]);
    assert_eq!(a.code, 0);
    let envelope = a.json();
    assert_eq!(
        envelope["next"][0],
        json!({
            "command": "pile doctor",
            "why": "says why a [[properties]] table is not read",
        })
    );
    let v = &envelope["result"];
    assert_eq!(v["measures"]["sensitivity"]["fallback"], "unread");
    assert_eq!(
        v["measures"]["sensitivity"]["blast_radius"]["name"],
        "critical"
    );
    assert_eq!(v["measures"]["sensitivity"]["levels"][1]["name"], "high");
    assert_eq!(v["measures"]["reach"]["fallback"], json!(null));
    // The table is answered for, so it is not listed on its own.
    assert_eq!(v["unread"], json!([]));
    assert_eq!(v["total"]["measures"], 2);
}

#[test]
fn a_measure_the_change_removes_is_answered_as_the_first_side_declares_it() {
    let r = measured();
    let a = TYPES
        .find("[[properties]]\nname = \"sensitivity\"")
        .unwrap();
    let b = TYPES.find("[[properties]]\nname = \"reach\"").unwrap();
    words(&r, &format!("{}{}", &TYPES[..a], &TYPES[b..]));
    r.write("release/file", "changed\n");
    r.commit("no sensitivity any more");
    let a = r.answered(&[], &["impact", "main...HEAD", "--format", "text"]);
    assert_eq!(a.code, 0);
    contains!(
        a.stdout,
        "sensitivity  low < high < critical  how careful a change has to be\n   \
         the change removed the measure: answered as the first side declares it\n   \
         blast radius  critical  what signs a release\n   \
         critical      @release  :/release  bbbbbbbb  what signs a release\n"
    );
    assert!(!a.stdout.contains("pile doctor"), "{}", a.stdout);
    let a = r.answered(&[], &["impact", "main...HEAD", "--format", "json"]);
    let envelope = a.json();
    assert_eq!(envelope["next"][0]["command"], "pile gitdiff main...HEAD");
    let v = &envelope["result"];
    assert_eq!(v["measures"]["sensitivity"]["fallback"], "removed");
    assert_eq!(
        v["measures"]["sensitivity"]["blast_radius"]["name"],
        "critical"
    );
    assert_eq!(v["unread"], json!([]));

    // The same for a measure the change makes no measure of a pile's.
    r.git(&["switch", "-q", "-c", "other", "main"]);
    words(
        &r,
        &TYPES.replace(
            "name = \"sensitivity\"\non = [\"pile\"]",
            "name = \"sensitivity\"\non = [\"external\"]",
        ),
    );
    r.write("site/file", "changed\n");
    r.commit("sensitivity is an external's now");
    let v = r.result(&["impact", "main...HEAD"]);
    assert_eq!(v["measures"]["sensitivity"]["fallback"], "removed");
    assert_eq!(v["measures"]["sensitivity"]["blast_radius"]["name"], "high");
}

#[test]
fn a_table_that_is_not_read_and_was_no_measure_is_listed_once_on_its_own() {
    let r = measured();
    words(
        &r,
        &format!(
            "{TYPES}\n[[properties]]\nname = \"risk\"\non = [\"pile\"]\n\
             levels = [\n  {{ name = \"some\" }},\n]\n"
        ),
    );
    r.write("notes/file", "changed\n");
    r.commit("a new measure, written wrong");
    let line = TYPES.lines().count() + 2;
    let a = r.answered(&[], &["impact", "main...HEAD", "--format", "text"]);
    assert_eq!(a.code, 0);
    contains!(
        a.stdout,
        "   blast radius  low  drafts and experiments\n",
        &format!(
            "\nnot read at the second side: pile doctor says why, and nothing says whether a \
             measure was meant\n   \
             [[properties]] risk  :/words/.pile/types.toml:{line}\n\n\
             2 of 6 piles changed\n"
        )
    );
    assert!(!a.stdout.contains("\nrisk  "), "{}", a.stdout);
    let a = r.answered(&[], &["impact", "main...HEAD", "--format", "json"]);
    let envelope = a.json();
    assert_eq!(envelope["next"][0]["command"], "pile doctor");
    let v = &envelope["result"];
    assert_eq!(
        v["unread"],
        json!([{"name": "risk", "file": ":/words/.pile/types.toml", "line": line}])
    );
    assert_eq!(v["total"]["unread"], 1);
    assert_eq!(v["measures"]["sensitivity"]["fallback"], json!(null));
    assert_eq!(v["measures"].as_object().unwrap().len(), 2);

    // With no measure on either side, a table that is not read is no
    // reason to say that none is declared.
    let bare = Repo::new();
    bare.declare(".", "a", "top");
    bare.commit("lay out");
    words(
        &bare,
        "version = \"gitpile/1\"\n\n[[properties]]\nname = \"risk\"\non = [\"pile\"]\n",
    );
    let a = bare.answered(&[], &["impact", "--format", "text"]);
    assert_eq!(a.code, 0);
    assert!(!a.stdout.contains("no measure is declared"), "{}", a.stdout);
    contains!(
        a.stdout,
        "   [[properties]] risk  :/words/.pile/types.toml:3\n"
    );
    let a = bare.answered(&[], &["impact", "--format", "json"]);
    let envelope = a.json();
    assert_eq!(envelope["next"][0]["command"], "pile doctor");
    assert_eq!(envelope["result"]["measures"], json!({}));
}

/// A measure whose order is not the order of its levels' names, on piles
/// whose names sort against their levels: @a stands at green, the least,
/// @b at red, the most, and @c at amber.
const LIGHTS: &str = r#"version = "gitpile/1"

[[properties]]
name = "alarm"
on = ["pile"]
levels = [
  { name = "green", means = "nothing to do" },
  { name = "amber", means = "look at it today" },
  { name = "red", means = "stop and look now" },
]

[[properties]]
name = "width"
on = ["pile"]
levels = [
  { name = "wide", means = "the least" },
  { name = "narrow", means = "the most" },
]
"#;

#[test]
fn the_order_is_the_one_the_levels_are_written_in_and_not_the_order_of_any_name() {
    let r = Repo::new();
    r.declare(".", "0", "top");
    words(&r, LIGHTS);
    for (pile, id, alarm, width) in [
        ("a", "a", "green", "narrow"),
        ("b", "b", "red", "wide"),
        ("c", "c", "amber", "wide"),
    ] {
        r.declare(pile, id, pile);
        r.write(
            &format!("{pile}/.pile/pile.toml"),
            &gives(&[("alarm", alarm), ("width", width)]),
        );
        r.write(&format!("{pile}/file"), "as it was\n");
    }
    r.commit("lay out");
    r.git(&["switch", "-q", "-c", "work"]);
    touch(&r, &["a", "b", "c"]);
    assert_eq!(
        r.stdout(&["impact", "main...HEAD"])
            .split_once("\n\n")
            .unwrap()
            .1,
        "alarm  green < amber < red\n   \
         blast radius  red  stop and look now\n   \
         red           @b  :/b  bbbbbbbb  stop and look now\n   \
         amber         @c  :/c  cccccccc  look at it today\n   \
         green         @a  :/a  aaaaaaaa  nothing to do\n\n\
         width  wide < narrow\n   \
         blast radius  narrow  the most\n   \
         narrow        @a  :/a  aaaaaaaa  the most\n   \
         wide          @b  :/b  bbbbbbbb  the least\n   \
         wide          @c  :/c  cccccccc  the least\n\n\
         3 of 5 piles changed\n"
    );
    let v = r.result(&["impact", "main...HEAD"]);
    assert_eq!(v["measures"]["alarm"]["blast_radius"]["name"], "red");
    assert_eq!(v["measures"]["width"]["blast_radius"]["name"], "narrow");
    let order = |measure: &str| -> Vec<String> {
        v["measures"][measure]["piles"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["name"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(order("alarm"), ["b", "c", "a"]);
    assert_eq!(order("width"), ["a", "b", "c"]);
    // A change that touches one pile has its level, on each measure.
    r.git(&["switch", "-q", "-c", "less", "main"]);
    touch(&r, &["c"]);
    let v = r.result(&["impact", "main...HEAD"]);
    assert_eq!(v["measures"]["alarm"]["blast_radius"]["name"], "amber");
    assert_eq!(v["measures"]["width"]["blast_radius"]["name"], "wide");
}

#[test]
fn it_names_its_revisions_as_gitdiff_does_and_touches_the_piles_gitdiff_lists() {
    let r = measured();
    touch(&r, &["notes"]);
    r.git(&["switch", "-q", "main"]);
    touch(&r, &["release"]);
    r.git(&["switch", "-q", "work"]);
    r.write("site/file", "not committed\n");
    r.write("docs/untracked", "as in git diff, not part of the change\n");
    for args in [
        &["main...work"][..],
        &["main..work"],
        &["main", "work"],
        &["main..."],
        &["main"],
        &[],
    ] {
        let listed = |command: &str| -> Vec<serde_json::Value> {
            let mut all = vec![command];
            all.extend(args);
            let v = r.result(&all);
            let piles = match command {
                "gitdiff" => v["piles"].as_array().unwrap().clone(),
                _ => v["measures"]["sensitivity"]["piles"]
                    .as_array()
                    .unwrap()
                    .clone(),
            };
            let mut paths: Vec<serde_json::Value> =
                piles.iter().map(|p| p["path"].clone()).collect();
            paths.sort_by_key(|p| p.to_string());
            paths.push(v["from"].clone());
            paths.push(v["merge_base"].clone());
            paths.push(v["to"].clone());
            paths
        };
        assert_eq!(listed("impact"), listed("gitdiff"), "{args:?}");
    }
    // With two dots, what main changed since is part of the difference.
    let v = r.result(&["impact", "main..work"]);
    assert_eq!(
        v["measures"]["sensitivity"]["blast_radius"]["name"],
        "critical"
    );
    let v = r.result(&["impact", "main...work"]);
    assert_eq!(v["measures"]["sensitivity"]["blast_radius"]["name"], "low");
    // Against the working copy, the next command is typed the same way.
    let a = r.answered(&[], &["impact", "--format", "json"]);
    assert_eq!(a.json()["next"][0]["command"], "pile gitdiff");
    let a = r.answered(&[], &["impact", "main", "work", "--format", "json"]);
    assert_eq!(a.json()["next"][0]["command"], "pile gitdiff main..work");
}

#[test]
fn what_it_cannot_compare_it_refuses_as_gitdiff_does() {
    let r = measured();
    let v = r.refused(&["impact", "gone"], 2);
    assert_eq!(v["error"]["code"], "unknown-revision");
    let v = r.refused(&["impact", "main", "work", "main"], 2);
    assert_eq!(v["error"]["code"], "usage");
    assert_eq!(
        v["error"]["message"],
        "pile impact takes two revisions at most, and was given 3"
    );
    assert_eq!(v["next"][0]["command"], "pile impact --help");
    let v = r.refused(&["impact", "main..work", "main"], 2);
    assert_eq!(
        v["error"]["message"],
        "pile impact takes a range, a..b or a...b, or two revisions, and not both"
    );
    let a = r.answered(&[], &["impact", "--format", "markdown"]);
    assert_eq!(a.code, 2);
    contains!(a.stderr, "pile impact answers in text or json");

    r.git(&["switch", "-q", "--orphan", "alone"]);
    r.declare(".", "a", "top");
    r.commit("a history of its own");
    let v = r.refused(&["impact", "main...alone"], 1);
    assert_eq!(v["error"]["code"], "no-shared-history");

    let bare = Repo::new();
    bare.write("a", "a\n");
    bare.commit("a");
    let v = bare.refused(&["impact"], 1);
    assert_eq!(v["error"]["code"], "no-piles");
}

#[test]
fn how_the_revisions_are_typed_is_refused_before_where_it_runs() {
    let dir = outside();
    let a = answered(
        dir.path(),
        &[],
        &["impact", "a", "b", "c", "--format", "json"],
    );
    assert_eq!(a.code, 2);
    assert_eq!(a.json()["error"]["code"], "usage");
    let a = answered(
        dir.path(),
        &[],
        &["impact", "a..b", "c", "--format", "json"],
    );
    assert_eq!(a.code, 2);
    assert_eq!(a.json()["error"]["code"], "usage");
    // Typed as it should be, it is where it runs that is refused.
    let a = answered(dir.path(), &[], &["impact", "a", "b", "--format", "json"]);
    assert_eq!(a.code, 1);
    assert_eq!(a.json()["error"]["code"], "not-a-repository");
}

#[test]
fn help_says_what_a_blast_radius_is_and_pile_lists_the_command() {
    let r = Repo::new();
    contains!(
        r.stdout(&["impact", "--help"]),
        "A change's blast radius on a measure is the\nhighest level among the piles it touches.",
        "  pile impact <a>...<b>     where b left a, their merge base, and b\n",
        "impact exits 0\nwhatever the levels are",
        "A change cannot lower its own blast radius.",
        "counts at the higher of the two",
        "A pile the change removed counts at the level\nit had",
        "Nor can a change take away the measure it is read by.",
        "is still answered, as the\nfirst side declares it",
        "is listed once, under not read",
        "A measure's fallback is null",
        "It is null both when every\ntouched pile is unknown and when no pile changed",
        "total.changed and\ntotal.removed",
        "result.measures.<name>.blast_radius",
        "  pile impact origin/main...HEAD               a pull request into main\n",
        "  unknown-revision         2  a side names no revision"
    );
    assert_eq!(
        r.stdout(&["help", "impact"]),
        r.stdout(&["impact", "--help"])
    );
    contains!(
        r.stdout(&["--help"]),
        "  impact      A change's blast radius on each measure: the highest level it touches\n"
    );
}
