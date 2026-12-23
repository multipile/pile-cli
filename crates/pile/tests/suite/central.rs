//! Piles declared centrally, from `.pile/piles/<name>/` at the top of the
//! repository: declared with `init --central`, read beside in-tree piles as
//! one tree, changed with `set in-repo-path`, and what doctor and the other
//! commands say when a central declaration is wrong.

use serde_json::{Value, json};

use crate::harness::*;

/// Writes a central pile's config and intent by hand: the pile named name,
/// covering path, with the id made from id.
fn central(r: &Repo, name: &str, id: &str, path: &str) {
    r.write(
        &format!(".pile/piles/{name}/config"),
        &format!(
            "kind = gitpile\nversion = 1\nid = {}\nin-repo-path = {path}\n",
            id_of(id)
        ),
    );
    r.write(
        &format!(".pile/piles/{name}/intent.md"),
        &format!(
            "The {name}.\n\nRead this pile to find out about {name}. Change it when it does.\n"
        ),
    );
}

/// The links of the piles, written in each one's home: billing relies on
/// posts and on shared, and posts on shared.
const BILLING_LINKS: &str = "version = \"gitpile/1\"\n\n[[edges]]\ntype = \"relies-on\"\ntarget = \"@posts\"\ntitle = \"reads the posts\"\n\n[[edges]]\ntype = \"relies-on\"\ntarget = \"@shared\"\ntitle = \"takes its types\"\n";
const POSTS_LINKS: &str = "version = \"gitpile/1\"\n\n[[edges]]\ntype = \"relies-on\"\ntarget = \"@shared\"\ntitle = \"takes its types\"\n";
const TYPES: &str = "version = \"gitpile/1\"\n\n[[edge-types]]\nname = \"relies-on\"\ntitle = \"one cannot work without the other\"\nsource = [\"pile\"]\ntarget = [\"pile\"]\n";

/// One repository: the top and an aux pile in the tree, and `@billing`,
/// `@posts` and `@shared`, each in the tree when `central` is false, and
/// `@billing` and `@shared` centrally when it is true. The two give the
/// same piles.
fn shop(centrally: bool) -> Repo {
    let r = Repo::new();
    r.declare(".", "a", "top");
    r.intent(
        ".",
        "The shop.\n\nRead this pile to find out about it. Change it when it changes.\n",
    );
    r.write(
        "aux/.pile/config",
        &format!(
            "kind = auxiliary-gitpile\nversion = 1\nid = {}\nname = words\n",
            id_of("b")
        ),
    );
    r.intent(
        "aux",
        "The words.\n\nRead this pile to find out about them. Change it when they do.\n",
    );
    r.write("aux/.pile/types.toml", TYPES);
    let in_tree = |path: &str, id: &str, name: &str| {
        r.declare(path, id, name);
        r.intent(
            path,
            &format!(
                "The {name}.\n\nRead this pile to find out about {name}. Change it when it does.\n"
            ),
        );
    };
    in_tree("services/posts", "c", "posts");
    r.write("services/posts/.pile/links.toml", POSTS_LINKS);
    if centrally {
        central(&r, "billing", "d", "services/billing");
        r.write(".pile/piles/billing/links.toml", BILLING_LINKS);
        central(&r, "shared", "e", "shared");
    } else {
        in_tree("services/billing", "d", "billing");
        r.write("services/billing/.pile/links.toml", BILLING_LINKS);
        in_tree("shared", "e", "shared");
    }
    r.write("services/billing/pay.rs", "fn pay() {}\n");
    r.write("services/posts/post.rs", "fn post() {}\n");
    r.write("shared/types.rs", "pub struct Id;\n");
    r.commit("lay out the shop");
    r
}

/// A json value with every key named in `drop` taken out, at every depth.
fn without(mut v: Value, drop: &[&str]) -> Value {
    match &mut v {
        Value::Object(map) => {
            for key in drop {
                map.remove(*key);
            }
            for value in map.values_mut() {
                *value = without(value.take(), drop);
            }
        }
        Value::Array(items) => {
            for item in items.iter_mut() {
                *item = without(item.take(), drop);
            }
        }
        _ => {}
    }
    v
}

#[test]
fn init_central_declares_the_directory_from_the_top() {
    let r = Repo::new();
    r.declare(".", "a", "top");
    r.write("services/billing/pay.rs", "fn pay() {}\n");
    let v = r.result_in(
        "services/billing",
        &["init", "--central", "--set", "name=billing"],
    );
    assert_eq!(v["path"], ":/services/billing");
    assert_eq!(v["name"], "billing");
    assert_eq!(v["layout"], "central");
    assert_eq!(v["home"], ":/.pile/piles/billing");
    assert_eq!(v["to_commit"][0]["path"], ":/.pile/piles/billing");
    let config = r.read(".pile/piles/billing/config");
    contains!(
        config,
        "in-repo-path = services/billing\n",
        "kind = gitpile\n"
    );
    assert!(!config.contains("name ="), "{config}");
    contains!(r.read(".pile/piles/billing/intent.md"), "<!--");
    assert!(!r.path().join("services/billing/.pile").exists());

    let shown = r.result(&["show", "@billing"]);
    assert_eq!(shown["path"], ":/services/billing");
    assert_eq!(shown["layout"], "central");
    assert_eq!(shown["home"], ":/.pile/piles/billing");

    // The text says where the pile's declarations went.
    let r = Repo::new();
    r.write("lib/a.rs", "a\n");
    let a = r.answered_in("lib", &[], &["init", "--central", "--set", "name=lib"]);
    assert_eq!(a.code, 0, "{}", a.stderr);
    contains!(
        a.stdout,
        "pile      :/lib\n",
        "home      :/.pile/piles/lib, central: the directory has no .pile/ of its own\n"
    );
}

#[test]
fn init_central_warns_when_git_ignores_the_home() {
    let r = Repo::new();
    r.write(".gitignore", ".pile/piles/bill*\n");
    r.commit("Ignore a home");
    r.write("services/pay.rs", "fn pay() {}\n");
    let args = ["init", "--central", "--set", "name=billing"];
    let a = r.answered_in("services", &[], &args);
    assert_eq!(a.code, 0, "{}", a.stderr);
    contains!(
        a.stdout,
        "warning: git ignores :/.pile/piles/billing,\n\
         by the rule \".pile/piles/bill*\", at :/.gitignore:1.\n",
        "\n  git add -f :/.pile/piles/billing\n"
    );
    assert!(!r.stdout(&["list"]).contains("@billing"));
    r.git(&["add", "-f", ":/.pile/piles/billing"]);
    contains!(r.stdout(&["list"]), "@billing  :/services");

    // The home is what is asked about, and not the directory it covers.
    let args = ["init", "--central", "--set", "name=lib"];
    r.write("lib/a.rs", "a\n");
    let v = r.result_in("lib", &args);
    assert_eq!(v["ignored"], Value::Null);
}

#[test]
fn init_central_refuses_with_no_name_at_the_top_and_where_a_pile_is() {
    let r = shop(true);
    r.write("tools/run.sh", "run\n");
    let code = |dir: &str, args: &[&str], exit: i32| -> Value {
        r.refused_in(dir, args, exit)["error"].clone()
    };
    let e = code("services", &["init", "--central"], 2);
    assert_eq!(e["code"], "name-required");
    let e = code(".", &["init", "--central", "--set", "name=top2"], 2);
    assert_eq!(e["code"], "usage");
    contains!(
        e["message"].as_str().unwrap(),
        "pile init without --central"
    );
    let e = code("tools", &["init", "--central", "--set", "name=posts"], 1);
    assert_eq!(e["code"], "name-taken");
    // A directory declared in either layout is a pile already, whichever
    // way it is declared again.
    let e = code(
        "services/posts",
        &["init", "--central", "--set", "name=p"],
        1,
    );
    assert_eq!(e["code"], "already-a-pile");
    let e = code("services/billing", &["init"], 1);
    assert_eq!(e["code"], "already-a-pile");
    let e = code(
        "services/billing",
        &["init", "--central", "--set", "name=b"],
        1,
    );
    assert_eq!(e["code"], "already-a-pile");
    let e = code("tools", &["init", "--set", "in-repo-path=tools"], 2);
    assert_eq!(e["code"], "not-settable");
    assert!(!r.path().join(".pile/piles/p").exists());
}

#[test]
fn a_mixed_repository_reads_as_one_tree() {
    let r = shop(true);
    let list = r.result(&["list"]);
    let by: Vec<(String, String, String)> = list["piles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p["path"].as_str().unwrap().to_string(),
                p["layout"].as_str().unwrap().to_string(),
                p["home"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    let s = |a: &str, b: &str, c: &str| (a.to_string(), b.to_string(), c.to_string());
    assert_eq!(
        by,
        [
            s(":/", "in-tree", ":/.pile"),
            s(":/aux", "in-tree", ":/aux/.pile"),
            s(":/services/billing", "central", ":/.pile/piles/billing"),
            s(":/services/posts", "in-tree", ":/services/posts/.pile"),
            s(":/shared", "central", ":/.pile/piles/shared"),
        ]
    );
    let text = r.stdout(&["list"]);
    contains!(text, "home :/.pile/piles/billing\n");
    assert!(!text.contains("home :/.pile\n"), "{text}");

    let show = r.stdout(&["show", "@billing"]);
    contains!(
        show,
        "@billing  :/services/billing  ",
        "   mounted   services/billing in @top\n",
        "   parent    @top  :/  ",
        "   home      :/.pile/piles/billing, central\n",
        "-> relies-on  @posts",
        "\n:/.pile/piles/billing/intent.md\n\nThe billing.\n"
    );
    contains!(
        r.stdout(&["show", "@top"]),
        "   home      :/.pile, in-tree\n"
    );

    let which = r.result(&["which", "services/billing/pay.rs", "shared/types.rs"]);
    let owners: Vec<&str> = which["piles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect();
    assert_eq!(owners, ["billing", "shared"], "{which}");

    // Its own files are under its directory; its declarations are in the
    // top's directory, so the top lists them.
    let files = r.stdout(&["files", "@billing"]);
    contains!(files, ":/services/billing/pay.rs");
    assert!(!files.contains(".pile/piles"), "{files}");
    contains!(r.stdout(&["files", "@top"]), ":/.pile/piles/billing/config");

    // A change to its declarations is its own, not the top's.
    r.write(".pile/piles/billing/intent.md", "The billing, rewritten.\n");
    let status = r.result(&["status", "--all"]);
    let changed: Vec<(String, Vec<String>)> = status["piles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p["path"].as_str().unwrap().to_string(),
                p["entries"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|c| c["path"].as_str().unwrap().to_string())
                    .collect::<Vec<_>>(),
            )
        })
        .filter(|(_, c)| !c.is_empty())
        .collect();
    assert_eq!(
        changed,
        [(
            ":/services/billing".to_string(),
            vec![":/.pile/piles/billing/intent.md".to_string()]
        )],
        "{status}"
    );
    r.commit("rewrite billing's intent");
    let log = r.result(&["log", "@billing"]);
    assert_eq!(log["commits"][0]["intent_written"], true, "{log}");
    // The top's own history has only the commit that laid it out.
    let top = r.result(&["log", "@top"]);
    assert_eq!(top["total"], 1, "{top}");
}

#[test]
fn a_mixed_repository_gives_the_graph_it_would_give_declared_in_the_tree() {
    let (tree, mixed) = (shop(false), shop(true));
    let fields = ["layout", "home", "at", "written_in"];
    let list = |r: &Repo| without(r.result(&["list"]), &fields);
    assert_eq!(list(&tree), list(&mixed));
    let listed = |r: &Repo| without(r.result(&["list", "--tree"]), &fields);
    assert_eq!(listed(&tree), listed(&mixed));
    for program in [
        "?- node(N, pile, P).",
        "?- edge(E, Source, T, Target).",
        "?- prop(N, path, P).",
    ] {
        let q = |r: &Repo| without(r.result(&["query", program]), &fields);
        assert_eq!(q(&tree), q(&mixed), "{program}");
    }
    for pile in ["@top", "@billing", "@posts", "@shared"] {
        let links = |r: &Repo| without(r.result(&["show", pile])["links"].take(), &fields);
        assert_eq!(links(&tree), links(&mixed), "{pile}");
        let s = |r: &Repo| {
            let v = r.result(&["show", pile]);
            json!([v["mount"], v["parent"], v["children"]])
        };
        assert_eq!(s(&tree), s(&mixed), "{pile}");
    }
    let rows = mixed.result(&["query", "?- edge(E, Source, T, Target)."]);
    assert_eq!(
        rows["answers"][0]["rows"].as_array().map(Vec::len),
        Some(3),
        "{rows}"
    );
}

#[test]
fn set_in_repo_path_points_a_central_pile_at_its_directory_after_a_move() {
    let r = shop(true);
    r.git(&["mv", "services/billing", "services/payments"]);
    let report = r.refused(&["doctor"], 1);
    let billing = report["result"]["piles"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "billing")
        .unwrap()
        .clone();
    assert_eq!(billing["problems"][0]["code"], "path-moved", "{billing}");
    assert_eq!(billing["home"], ":/.pile/piles/billing");
    assert_eq!(billing["layout"], "central");

    let v = r.result(&["set", "in-repo-path", "services/payments", "@billing"]);
    assert_eq!(v["key"], "in-repo-path");
    assert_eq!(v["value"], "services/payments");
    assert_eq!(v["was"], "services/billing");
    assert_eq!(v["path"], ":/services/payments");
    assert_eq!(v["written"], true);
    contains!(
        r.read(".pile/piles/billing/config"),
        "in-repo-path = services/payments\n"
    );
    assert_eq!(r.answered(&[], &["doctor"]).code, 0);
    let again = r.result(&["set", "in-repo-path", "services/payments", "@billing"]);
    assert_eq!(again["written"], false);

    for (args, code, exit) in [
        (
            &["set", "in-repo-path", "services/x", "@posts"][..],
            "not-in-layout",
            1,
        ),
        (
            &["set", "in-repo-path", ":/x", "@billing"],
            "invalid-value",
            2,
        ),
        (
            &["set", "in-repo-path", "a/../b", "@billing"],
            "invalid-value",
            2,
        ),
        (
            &["set", "in-repo-path", "a/.pile", "@billing"],
            "invalid-value",
            2,
        ),
        (
            &["set", "in-repo-path", "shared", "@billing"],
            "already-a-pile",
            1,
        ),
        (
            &["set", "--forget", "in-repo-path", "@billing"],
            "invalid-value",
            2,
        ),
        (&["set", "in-repo-path"], "usage", 2),
    ] {
        let v = r.refused(args, exit);
        assert_eq!(v["error"]["code"], code, "{args:?}: {v}");
    }
}

#[test]
fn set_name_refuses_a_central_pile_and_says_the_move_that_renames_it() {
    let r = shop(true);
    let v = r.refused(&["set", "name", "payments", "@billing"], 1);
    assert_eq!(v["error"]["code"], "not-in-layout");
    assert_eq!(
        v["next"][0]["command"],
        "git mv .pile/piles/billing .pile/piles/payments"
    );
    let v = r.refused(&["set", "--forget", "name", "@billing"], 1);
    assert_eq!(v["error"]["code"], "not-in-layout");
    // The move it says renames it, and nothing else changes.
    r.git(&["mv", ".pile/piles/billing", ".pile/piles/payments"]);
    let shown = r.result(&["show", "@payments"]);
    assert_eq!(shown["path"], ":/services/billing");
    assert_eq!(shown["id"], id_of("d"));
}

/// The codes of the problems doctor finds in the home at dir.
fn problems(report: &Value, home: &str) -> Vec<String> {
    let row = report["result"]["piles"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["home"] == home)
        .unwrap_or_else(|| panic!("no row of {home}: {report}"));
    row["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["code"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn a_directory_declared_in_both_layouts_is_reported_and_refused() {
    let r = shop(true);
    r.declare("services/billing", "f", "");
    r.intent(
        "services/billing",
        "Billing again.\n\nRead it. Change it.\n",
    );
    let report = r.refused(&["doctor"], 1);
    assert_eq!(
        problems(&report, ":/.pile/piles/billing"),
        ["path-claimed-twice"]
    );
    assert_eq!(
        problems(&report, ":/services/billing/.pile"),
        ["path-claimed-twice"]
    );
    let text = r.answered(&[], &["doctor", "--format", "text"]).stdout;
    contains!(
        text,
        ":/services/billing is declared by :/services/billing/.pile too, and a path is one pile's"
    );
    for args in [&["list"][..], &["show", "@posts"], &["status"]] {
        let v = r.refused(args, 1);
        assert_eq!(v["error"]["code"], "path-claimed-twice", "{args:?}");
        contains!(
            v["error"]["message"].as_str().unwrap(),
            ":/services/billing is declared twice, by "
        );
        assert_eq!(v["next"][0]["command"], "pile doctor");
    }
}

#[test]
fn doctor_reports_each_way_a_central_declaration_is_wrong() {
    let r = shop(true);
    // A path that is none, a folder that is not a name, a key of the other
    // layout in each, and a path git ignores.
    central(&r, "climbs", "1", "../outside");
    central(&r, "Upper", "2", "upper");
    r.write("upper/u.rs", "u\n");
    r.write(
        ".pile/piles/named/config",
        &format!(
            "kind = gitpile\nversion = 1\nid = {}\nname = named\nin-repo-path = named\n",
            id_of("3")
        ),
    );
    r.write(
        ".pile/piles/named/intent.md",
        "Named.\n\nRead it. Change it.\n",
    );
    r.write("named/n.rs", "n\n");
    r.write(
        "services/posts/.pile/config",
        &format!(
            "kind = gitpile\nversion = 1\nid = {}\nname = posts\nin-repo-path = services/posts\n",
            id_of("c")
        ),
    );
    central(&r, "ignored", "4", "build");
    r.write("build/out.o", "o\n");
    r.write(".gitignore", "build/\n");
    let report = r.refused(&["doctor"], 1);
    assert_eq!(problems(&report, ":/.pile/piles/climbs"), ["path-invalid"]);
    assert_eq!(problems(&report, ":/.pile/piles/Upper"), ["invalid-name"]);
    assert_eq!(
        problems(&report, ":/.pile/piles/named"),
        ["key-not-in-layout"]
    );
    assert_eq!(
        problems(&report, ":/services/posts/.pile"),
        ["key-not-in-layout"]
    );
    assert_eq!(problems(&report, ":/.pile/piles/ignored"), ["path-gone"]);

    let text = r.answered(&[], &["doctor", "--format", "text"]).stdout;
    contains!(
        text,
        "   home      :/.pile/piles/climbs, central\n",
        ":/.pile/piles/climbs/config:4: the config does not say which path the pile covers",
        ":/.pile/piles/named/config:4: name is a key of an in-tree pile's config",
        "To rename the pile, git mv .pile/piles/named .pile/piles/<name>",
        ":/services/posts/.pile/config:5: in-repo-path is a key of a central pile's config",
        "git sees no file under :/build",
    );
    // A path that is none, and a folder that is no name, refuse every other
    // command as a config that cannot be read does.
    let v = r.refused(&["list"], 1);
    assert_eq!(v["error"]["code"], "unreadable-config");
}

/// The finding of `@billing`'s home, the first of its problems.
fn billing_problem(r: &Repo) -> Value {
    let report = r.refused(&["doctor"], 1);
    report["result"]["piles"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["home"] == ":/.pile/piles/billing")
        .unwrap()["problems"][0]
        .clone()
}

#[test]
fn doctor_says_where_git_moved_a_central_pile_s_directory_committed_or_not() {
    let r = shop(true);
    r.write("services/billing/src/invoice.rs", "fn invoice() {}\n");
    r.commit("invoices");
    std::fs::create_dir_all(r.path().join("apps")).unwrap();
    r.git(&["mv", "services/billing", "apps/payments"]);
    for committed in [false, true] {
        if committed {
            r.commit("move billing");
        }
        let f = billing_problem(&r);
        assert_eq!(f["code"], "path-moved", "{committed}: {f}");
        assert_eq!(f["file"], ":/.pile/piles/billing/config");
        assert_eq!(f["line"], 4);
        assert_eq!(
            f["message"],
            "git sees no file under :/services/billing, the path its in-repo-path names: git \
             saw the folder move to :/apps/payments, and the pile covers nothing until its \
             in-repo-path names it"
        );
        assert_eq!(
            f["fix"],
            "point it at the folder where it is now: pile set in-repo-path apps/payments \
             @billing. Or move the pile into the tree, into apps/payments/.pile. pile guide \
             gitpile-layouts says how a pile moves from one layout to the other"
        );
    }
    let text = r.answered(&[], &["doctor", "--format", "text"]).stdout;
    contains!(
        text,
        ":/.pile/piles/billing/config:4: git sees no file under :/services/billing",
        "pile set in-repo-path apps/payments @billing",
    );

    // The fix it prints clears it.
    r.result(&["set", "in-repo-path", "apps/payments", "@billing"]);
    assert_eq!(r.answered(&[], &["doctor"]).code, 0);
}

#[test]
fn a_central_pile_s_directory_removed_or_split_is_gone_and_not_moved() {
    // Removed outright.
    let r = shop(true);
    r.git(&["rm", "-r", "-q", "services/billing"]);
    let f = billing_problem(&r);
    assert_eq!(f["code"], "path-gone", "{f}");
    contains!(
        f["fix"].as_str().unwrap(),
        "pile set in-repo-path <path> @billing, or move the pile into the tree",
        "pile guide gitpile-layouts",
    );

    // Split in two, so no one directory is where it went, committed.
    let r = shop(true);
    r.write("services/billing/src/invoice.rs", "fn invoice() {}\n");
    r.commit("invoices");
    for dir in ["apps/pay", "apps/invoices"] {
        std::fs::create_dir_all(r.path().join(dir)).unwrap();
    }
    r.git(&["mv", "services/billing/pay.rs", "apps/pay/pay.rs"]);
    r.git(&["mv", "services/billing/src", "apps/invoices/src"]);
    r.commit("split billing");
    assert_eq!(billing_problem(&r)["code"], "path-gone");
}

#[test]
fn a_move_onto_another_pile_s_path_or_into_a_directory_is_gone_and_not_moved() {
    // Onto the path @shared covers, which it emptied: the set a fix would
    // print refuses, as two piles would cover one path.
    let r = shop(true);
    r.git(&["rm", "-r", "-q", "shared"]);
    r.commit("empty shared");
    r.git(&["mv", "services/billing", "shared"]);
    assert_eq!(billing_problem(&r)["code"], "path-gone");
    r.commit("move billing onto shared");
    assert_eq!(billing_problem(&r)["code"], "path-gone");

    // One file moved into a directory that had files of its own: the
    // file moved, and the directory did not.
    let r = shop(true);
    r.write("web/index.html", "<p>shop</p>\n");
    r.commit("web");
    r.git(&["mv", "services/billing/pay.rs", "web/pay.rs"]);
    assert_eq!(billing_problem(&r)["code"], "path-gone");
    r.commit("move pay into web");
    assert_eq!(billing_problem(&r)["code"], "path-gone");
}

/// The path the fix of `@billing`'s `path-moved` points it at.
fn billing_moved_to(r: &Repo) -> String {
    let f = billing_problem(r);
    assert_eq!(f["code"], "path-moved", "{f}");
    let fix = f["fix"].as_str().unwrap();
    let rest = fix
        .strip_prefix("point it at the folder where it is now: pile set in-repo-path ")
        .unwrap();
    rest.split(' ').next().unwrap().to_string()
}

#[test]
fn a_committed_move_is_found_after_its_files_are_rewritten() {
    let r = shop(true);
    std::fs::create_dir_all(r.path().join("apps")).unwrap();
    r.git(&["mv", "services/billing", "apps/payments"]);
    r.commit("move billing");
    // Rewritten whole after the move: from before it to now, git pairs
    // nothing.
    r.write(
        "apps/payments/pay.rs",
        "pub fn charge(amount: u64) -> Result<(), String> {\n    todo!()\n}\n",
    );
    r.commit("rewrite payments");
    assert_eq!(billing_moved_to(&r), "apps/payments");
}

#[test]
fn a_directory_moved_twice_is_followed_to_where_it_is_now() {
    let r = shop(true);
    std::fs::create_dir_all(r.path().join("apps")).unwrap();
    r.git(&["mv", "services/billing", "apps/billing"]);
    r.commit("move billing");
    r.git(&["mv", "apps/billing", "apps/payments"]);
    assert_eq!(billing_moved_to(&r), "apps/payments");
    r.commit("rename billing");
    assert_eq!(billing_moved_to(&r), "apps/payments");
    r.result(&["set", "in-repo-path", "apps/payments", "@billing"]);
    assert_eq!(r.answered(&[], &["doctor"]).code, 0);
}

#[test]
fn a_copied_central_config_is_told_to_be_declared_again_centrally() {
    let r = shop(true);
    central(&r, "copy", "d", "copied");
    r.write("copied/c.rs", "c\n");
    let report = r.refused(&["doctor"], 1);
    let row = report["result"]["piles"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["home"] == ":/.pile/piles/copy")
        .unwrap()
        .clone();
    assert_eq!(row["problems"][0]["code"], "id-claimed-twice");
    assert_eq!(
        row["problems"][0]["fix"],
        "in the copy, remove its config, :/.pile/piles/copy/config, and run pile init --central \
         --set name=copy in :/copied, so it has an id of its own"
    );
}

#[test]
fn the_key_set_writes_is_completed() {
    let r = Repo::new();
    let out = command(bin(), r.path())
        .env("COMPLETE", "bash")
        .env("_CLAP_COMPLETE_INDEX", "2")
        .args(["--", "pile", "set", "in"])
        .output()
        .expect("running pile");
    assert!(out.status.success());
    contains!(String::from_utf8_lossy(&out.stdout), "in-repo-path");
}

#[test]
fn set_in_repo_path_refuses_a_file_and_says_when_no_file_is_under_the_path() {
    let r = shop(true);
    // A pile covers a directory, so a path that is a file is refused.
    let v = r.refused(
        &["set", "in-repo-path", "services/billing/pay.rs", "@billing"],
        2,
    );
    assert_eq!(v["error"]["code"], "invalid-value");
    contains!(
        v["error"]["message"].as_str().unwrap(),
        ":/services/billing/pay.rs is a file, and a pile covers a directory"
    );
    contains!(
        r.read(".pile/piles/billing/config"),
        "in-repo-path = services/billing\n"
    );

    // A directory not there yet is written, and the answer says doctor
    // reports path-gone until a file is under it.
    let v = r.result(&["set", "in-repo-path", "services/pay", "@billing"]);
    assert_eq!(v["written"], true);
    assert_eq!(v["path_gone"], true);
    let a = r.answered(
        &[],
        &[
            "set",
            "in-repo-path",
            "services/pay",
            "@billing",
            "--format",
            "text",
        ],
    );
    contains!(
        a.stdout,
        "note: git sees no file under :/services/pay yet, so pile doctor reports path-gone\n"
    );
    let report = r.refused(&["doctor"], 1);
    assert_eq!(problems(&report, ":/.pile/piles/billing"), ["path-gone"]);
    r.git(&["mv", "services/billing", "services/pay"]);
    assert_eq!(r.answered(&[], &["doctor"]).code, 0);
    let v = r.result(&["set", "in-repo-path", "services/pay", "@billing"]);
    assert_eq!(v["path_gone"], false);
}

#[test]
fn a_central_declaration_file_is_in_the_top_pile_by_path() {
    let r = shop(true);
    let v = r.result(&["which", ".pile/piles/billing/config"]);
    assert_eq!(v["piles"][0]["name"], "top", "{v}");
    assert_eq!(v["piles"][0]["path"], ":/");
    assert_eq!(v["piles"].as_array().map(Vec::len), Some(1), "{v}");
}

#[test]
fn gitdiff_gives_a_central_pile_the_changes_to_its_declarations() {
    let r = shop(true);
    r.git(&["switch", "-q", "-c", "work"]);
    r.write(".pile/piles/billing/links.toml", POSTS_LINKS);
    r.write(
        ".pile/piles/billing/intent.md",
        "The billing, again.\n\nRead this pile to find out about billing. Change it when it does.\n",
    );
    r.commit("rewrite billing");
    let v = r.result(&["gitdiff", "main..."]);
    let piles = v["piles"].as_array().unwrap();
    assert_eq!(piles.len(), 1, "{v}");
    assert_eq!(piles[0]["name"], "billing");
    assert_eq!(piles[0]["path"], ":/services/billing");
    assert_eq!(piles[0]["intent_changed"], true);
    assert_eq!(piles[0]["declarations_changed"], true);
    contains!(
        r.stdout(&["gitdiff", "main..."]),
        "@billing  :/services/billing  ",
        "   M  :/.pile/piles/billing/intent.md\n"
    );
    assert!(
        !r.stdout(&["gitdiff", "main..."]).contains("@top"),
        "the top is not changed"
    );
}

#[test]
fn a_central_piles_diagram_is_rendered_by_its_piles_path_and_its_name() {
    let r = shop(true);
    r.write(
        ".pile/piles/billing/diagrams/flow.diagram",
        &format!(
            "diagram dependency version=1 {{\n  title \"What billing relies on\"\n  \
             desc \"Billing reads the posts.\"\n  box billing pile:id=\"{}\"\n  \
             box posts pile:id=\"{}\"\n  line billing posts\n}}\n",
            id_of("d"),
            id_of("c")
        ),
    );
    r.commit("draw billing");
    let v = r.result(&["diagram", "render", ":/services/billing/flow"]);
    assert_eq!(v["path"], ":/.pile/piles/billing/diagrams/flow.diagram");
    assert_eq!(v["pile"]["name"], "billing");
    assert_eq!(v["out"], "flow.html");
    assert!(r.read("flow.html").starts_with("<!DOCTYPE html>"));
    let v = r.result(&["diagram", "render", "@billing/flow"]);
    assert_eq!(v["path"], ":/.pile/piles/billing/diagrams/flow.diagram");
}

#[test]
fn a_file_beside_the_central_homes_is_an_unread_file_in_no_pile() {
    let r = shop(true);
    r.write(".pile/piles/README", "the central piles\n");
    let v = r.result(&["doctor"]);
    assert_eq!(v["in_no_pile"][0]["code"], "unread-file", "{v}");
    assert_eq!(v["in_no_pile"][0]["file"], ":/.pile/piles/README");
    assert_eq!(v["total"]["notes"], 1, "{v}");
    let text = r.stdout(&["doctor", "--format", "text"]);
    contains!(text, "in no pile\n   note      :/.pile/piles/README: ");
}

#[test]
fn path_claimed_twice_says_how_to_remove_each_other_home() {
    let r = shop(true);
    r.declare("services/billing", "f", "");
    r.intent(
        "services/billing",
        "Billing again.\n\nRead it. Change it.\n",
    );
    let report = r.refused(&["doctor"], 1);
    let fix = |home: &str| -> String {
        let row = report["result"]["piles"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["home"] == home)
            .unwrap();
        row["problems"][0]["fix"].as_str().unwrap().to_string()
    };
    // The in-tree home is not committed, so only rm removes it; the central
    // one is, so git rm does.
    contains!(
        fix(":/.pile/piles/billing"),
        "To keep this one, rm -r services/billing/.pile."
    );
    contains!(
        fix(":/services/billing/.pile"),
        "To keep this one, git rm -r .pile/piles/billing."
    );
}
