//! What every reading command answers, pinned: each command run on a few
//! repositories that hold every kind of `.pile/` there is, and what it
//! printed, held to a file under `pinned/`.
//!
//! It guards a change that is meant to change nothing a user sees, such as
//! a refactor of how piles are read: a refactor that changes one answer
//! fails here, with the difference. A change that is meant to change an
//! answer records it again, and the difference is reviewed with the commit:
//!
//! ```sh
//! BLESS=1 nix develop -c cargo test -p pile --test suite pinned
//! ```
//!
//! What varies from run to run is pinned too: each commit is made at a
//! fixed time, so its id is the same on every run, the repository's place
//! on disk is printed as `<top>`, and the id `pile init` mints as
//! `<minted>`.

use std::path::Path;

use crate::harness::*;

/// The file a repository's answers are held to.
fn pinned(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/suite/pinned")
        .join(format!("{name}.txt"))
}

/// Holds what was answered to the file, or writes it when BLESS is set.
#[track_caller]
fn hold(name: &str, got: &str) {
    let file = pinned(name);
    if std::env::var_os("BLESS").is_some() {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, got).unwrap();
        return;
    }
    let want = std::fs::read_to_string(&file).unwrap_or_else(|e| {
        panic!(
            "{} cannot be read ({e}): record it with BLESS=1",
            file.display()
        )
    });
    if want == got {
        return;
    }
    let bare = |s: &str| s.replace("\r\n", "\n").trim_end_matches('\n').to_string();
    if bare(&want) == bare(got) {
        panic!(
            "the answers differ from {} only in their line endings or the final newline.\n\
             If the change is meant, record it again with BLESS=1 and review the difference.",
            file.display()
        );
    }
    let (w, g): (Vec<&str>, Vec<&str>) = (want.lines().collect(), got.lines().collect());
    let at = w
        .iter()
        .zip(&g)
        .position(|(a, b)| a != b)
        .unwrap_or(w.len().min(g.len()));
    let from = at.saturating_sub(8);
    panic!(
        "the answers differ from {} at line {}.\n--- pinned\n{}\n--- now\n{}\n\
         If the change is meant, record it again with BLESS=1 and review the difference.",
        file.display(),
        at + 1,
        w[from..(at + 8).min(w.len())].join("\n"),
        g[from..(at + 8).min(g.len())].join("\n"),
    );
}

/// The answers of one repository, as they are written to its file.
struct Session<'r> {
    r: &'r Repo,
    top: Vec<String>,
    out: String,
}

impl<'r> Session<'r> {
    fn new(r: &'r Repo) -> Session<'r> {
        let mut top = vec![r.path().display().to_string()];
        if let Ok(real) = std::fs::canonicalize(r.path()) {
            top.insert(0, real.display().to_string());
        }
        Session {
            r,
            top,
            out: String::new(),
        }
    }

    /// Runs `pile` in dir with args, as text and as json, and writes both
    /// answers down.
    fn ask_in(&mut self, dir: &str, args: &[&str]) {
        self.once(dir, args.to_vec());
        let mut json = args.to_vec();
        json.extend(["--format", "json"]);
        self.once(dir, json);
    }

    /// Runs `pile` with args as markdown too, which gitdiff alone answers
    /// in, and writes the three answers down.
    fn ask_markdown(&mut self, args: &[&str]) {
        self.ask(args);
        let mut all = args.to_vec();
        all.extend(["--format", "markdown"]);
        self.once(".", all);
    }

    /// Runs `pile` in dir with exactly these args, and writes its answer down.
    fn once(&mut self, dir: &str, all: Vec<&str>) {
        let a = self.r.answered_in(dir, &[], &all);
        let shown = if dir == "." {
            String::new()
        } else {
            format!("({dir}) ")
        };
        self.out.push_str(&format!(
            "$ {shown}pile {}\nexit {}\n{}",
            all.join(" "),
            a.code,
            self.clean(&a.stdout)
        ));
        if !a.stderr.is_empty() {
            self.out
                .push_str(&format!("--- stderr\n{}", self.clean(&a.stderr)));
        }
        self.out.push('\n');
    }

    /// What the shell's completion is offered for the argument after
    /// `pile show`, given what has been typed of it, as the script a shell
    /// registers asks the binary.
    fn offered(&mut self, typed: &str) {
        let out = command(bin(), self.r.path())
            .env("COMPLETE", "bash")
            .env("_CLAP_COMPLETE_INDEX", "2")
            .args(["--", "pile", "show", typed])
            .output()
            .expect("running pile");
        self.out.push_str(&format!(
            "$ complete pile show {typed}\nexit {}\n{}\n",
            out.status.code().unwrap_or(-1),
            self.clean(&String::from_utf8_lossy(&out.stdout))
        ));
        if !out.stderr.is_empty() {
            self.out.push_str(&format!(
                "--- stderr\n{}",
                self.clean(&String::from_utf8_lossy(&out.stderr))
            ));
        }
        self.out.push('\n');
    }

    fn ask(&mut self, args: &[&str]) {
        self.ask_in(".", args);
    }

    fn clean(&self, s: &str) -> String {
        let mut s = s.to_string();
        for top in &self.top {
            s = s.replace(top.as_str(), "<top>");
        }
        // How many bytes a render wrote is the diagrams crate's, and its
        // embedded fonts': nothing pile reads changes it, so it is not held.
        s.lines().map(hide_bytes).collect::<Vec<_>>().join("\n")
            + if s.ends_with('\n') { "\n" } else { "" }
    }

    /// Hides an id `pile init` minted, which is new on every run.
    fn minted(&mut self, config: &str) {
        let text = self.r.read(config);
        if let Some(id) = text
            .lines()
            .find_map(|l| l.strip_prefix("id = "))
            .map(str::trim)
        {
            self.out = self.out.replace(id, "<minted>");
            self.out = self.out.replace(&id[..8], "<minted>");
        }
    }
}

/// A render's size in bytes, as text (`(176548 bytes)`) or json
/// (`"bytes": 176548,`), written as `<bytes>`.
fn hide_bytes(line: &str) -> String {
    if let Some(at) = line.find("\"bytes\": ") {
        let rest = &line[at + 9..];
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        if digits > 0 {
            return format!("{}\"bytes\": \"<bytes>\"{}", &line[..at], &rest[digits..]);
        }
    }
    if let Some(end) = line.find(" bytes)")
        && let Some(open) = line[..end].rfind('(')
        && line[open + 1..end].chars().all(|c| c.is_ascii_digit())
    {
        return format!("{}(<bytes>{}", &line[..open], &line[end..]);
    }
    line.to_string()
}

/// The time each commit is made at, one day apart from 2026-01-01.
fn when(n: u32) -> String {
    format!("{} +0100", 1_767_225_600 + u64::from(n) * 86_400)
}

/// Commits everything, at the nth fixed time, so the commit's id is the
/// same on every run.
fn commit(r: &Repo, n: u32, subject: &str) {
    r.git(&["add", "-A"]);
    commit_staged(r.path(), n, subject);
}

fn commit_staged(dir: &Path, n: u32, subject: &str) {
    let out = command("git", dir)
        .args(["commit", "-q", "--allow-empty", "-m", subject])
        .env("GIT_AUTHOR_DATE", when(n))
        .env("GIT_COMMITTER_DATE", when(n))
        .output()
        .expect("running git");
    assert!(
        out.status.success(),
        "git commit: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A repository with no commit, whose first commit is made at a fixed time.
fn fresh() -> Repo {
    let r = Repo::empty();
    commit(&r, 0, "start");
    r
}

const TYPES: &str = r#"version = "gitpile/1"

[[node-types]]
name = "external"
title = "something outside the repository that a pile relies on"

[[edge-types]]
name = "relies-on"
title = "one cannot work without the other"
source = ["pile"]
target = ["pile", "external"]
"#;

fn relies_on(targets: &[(&str, &str)]) -> String {
    let mut text = "version = \"gitpile/1\"\n".to_string();
    for (target, title) in targets {
        text.push_str(&format!(
            "\n[[edges]]\ntype = \"relies-on\"\ntarget = \"{target}\"\ntitle = \"{title}\"\n"
        ));
    }
    text
}

fn services() -> String {
    format!(
        r#"diagram dependency version=1 {{
  title "Where the posts are kept"
  desc "The posts service keeps every post in the database."
  box posts pile:id="{}"
  box db pile:id="{}" as=store
  line posts db pile:edge="relies-on"
}}
"#,
        id_of("posts"),
        id_of("db")
    )
}

/// The diagram `@posts` keeps, of what the database relies on: `@db`, and
/// the git binary, a node that is not a pile.
fn kept() -> String {
    format!(
        r#"diagram dependency version=1 {{
  title "What the database relies on"
  desc "The database is versioned by the git binary."
  box db pile:id="{}" as=store
  box git pile:id="{}" pile:node-type=external
  line db git pile:edge="relies-on"
}}
"#,
        id_of("db"),
        id_of("a")
    )
}

/// A pile at path, named and with an intent.
fn pile(r: &Repo, path: &str, name: &str) {
    r.declare(path, name, name);
    r.intent(path, &format!("The {name}.\n\nRead this pile to find out about {name}. Change it when {name} changes.\n"));
}

/// A repository with nothing wrong in it: a root pile, an aux pile that
/// creates a type, piles nested in piles, links, a node, a diagram in the
/// root pile and one in a nested pile, and two commits after the first.
/// The working copy then changes a file, moves one, adds one, declares a
/// pile it has not committed, and retitles the node, which only the nested
/// pile's diagram draws.
fn healthy() -> Repo {
    let r = fresh();
    r.declare(".", "a", "top");
    r.intent(".", "The whole repository.\n");
    r.write(
        "aux/words/.pile/config",
        &format!(
            "kind = auxiliary-gitpile\nversion = 1\nid = {}\nname = words\n",
            id_of("b")
        ),
    );
    r.intent("aux/words", "The words this repository uses.\n");
    r.write("aux/words/.pile/types.toml", TYPES);
    r.write(
        ".pile/nodes.toml",
        "version = \"gitpile/1\"\n\n[[nodes]]\ntype = \"external\"\nname = \"git\"\ntitle = \"the git binary\"\n",
    );
    pile(&r, "services/posts", "posts");
    pile(&r, "services/posts/store", "db");
    pile(&r, "shared", "shared");
    r.write("services/posts/src/main.rs", "fn main() {}\n");
    r.write(
        "services/posts/store/schema.sql",
        "create table posts ();\n",
    );
    r.write("shared/types.rs", "pub struct Post;\n");
    r.write("README.md", "A repository.\n");
    r.write(
        "services/posts/.pile/links.toml",
        &relies_on(&[
            ("@db", "keeps every post in"),
            ("@shared", "takes its types from"),
            ("external:git", "shells out to"),
        ]),
    );
    r.write(
        "services/posts/store/.pile/links.toml",
        &relies_on(&[("external:git", "is versioned by")]),
    );
    r.write(".pile/diagrams/services.diagram", &services());
    r.write("services/posts/.pile/diagrams/kept.diagram", &kept());
    r.write(".pile/notes.md", "Kept here by another program.\n");
    commit(&r, 1, "declare the piles");

    r.write("shared/types.rs", "pub struct Post;\npub struct User;\n");
    r.write(
        "shared/.pile/links.toml",
        &relies_on(&[("external:git", "is versioned by")]),
    );
    commit(&r, 2, "shared gains a user");

    r.write("services/posts/src/main.rs", "fn main() { run() }\n");
    r.git(&["mv", "README.md", "shared/README.md"]);
    r.write("services/posts/src/new.rs", "// new\n");
    pile(&r, "tools", "tools");
    r.write("tools/run.sh", "#!/bin/sh\n");
    r.write(
        ".pile/nodes.toml",
        "version = \"gitpile/1\"\n\n[[nodes]]\ntype = \"external\"\nname = \"git\"\ntitle = \"git, 2.40 or later\"\n",
    );
    r
}

#[test]
fn a_healthy_repository_is_answered_as_pinned() {
    let r = healthy();
    let mut s = Session::new(&r);
    s.ask(&["doctor"]);
    s.ask(&["doctor", "--full"]);
    s.ask(&["doctor", "--diagrams"]);
    s.ask(&["list"]);
    s.ask(&["list", "--full"]);
    s.ask(&["list", "--tree"]);
    for p in ["@top", "@words", "@posts", "@db", "@shared", "@tools"] {
        s.ask(&["show", p]);
    }
    s.ask(&["show", "--full", "@posts"]);
    s.ask(&["show", "--at", "HEAD~1", "@shared"]);
    s.ask(&["show", "--at", "HEAD", "@tools"]);
    s.ask(&["show", "--at", "HEAD~2", "@posts"]);
    s.ask_in("services/posts/src", &["show"]);
    s.ask(&[
        "which",
        "services/posts/src/main.rs",
        "services/posts/store/schema.sql",
        ":/services/posts/.pile/links.toml",
        ":/.pile/diagrams/services.diagram",
        "aux/words/.pile/types.toml",
        "nowhere/new.rs",
        "@db",
    ]);
    s.ask(&["which", "--path", "services/posts/store", "tools"]);
    for p in ["@top", "@posts", "@db", "@words"] {
        s.ask(&["files", p]);
    }
    s.ask(&["status"]);
    s.ask(&["status", "--all"]);
    s.ask(&["status", "--brief"]);
    s.ask(&["gitdiff", "HEAD~2", "HEAD"]);
    s.ask(&["gitdiff", "--all", "HEAD~2..HEAD"]);
    s.ask(&["gitdiff", "HEAD~1"]);
    s.ask_markdown(&["gitdiff", "HEAD~2", "HEAD"]);
    s.ask(&["log", "@shared"]);
    s.ask(&["log", "@top"]);
    s.ask(&["log", "-n", "1", "@posts"]);
    s.ask(&["query", "?- edge(E, Source, \"relies-on\", Target)."]);
    s.ask(&["query", "?- node(N, external, P)."]);
    s.ask(&["diagram", "list"]);
    s.ask(&["diagram", "list", "--since", "HEAD~2"]);
    s.ask(&["diagram", "list", "--since", "HEAD"]);
    s.offered("@");
    s.offered(":/s");

    // The commands that write, last, since they change what the others read.
    s.ask(&["diagram", "render", "-o", "out/services.html", "services"]);
    s.ask(&["diagram", "render", "-o", "out/kept.html", "@posts/kept"]);
    s.ask(&[
        "diagram",
        "render",
        "--since",
        "HEAD~1",
        "-o",
        "out/kept-since.html",
        "kept",
    ]);
    s.ask(&["diagram", "render", "-o", "out/nothing.html", "nothing"]);
    s.ask_in("tools", &["set", "name", "tooling"]);
    r.write("fresh/a.txt", "a\n");
    s.ask_in("fresh", &["init"]);
    s.ask(&["list"]);
    s.ask(&["doctor"]);
    s.minted("fresh/.pile/config");
    hold("healthy", &s.out);
}

/// A node of type external for each name, as a declaration file.
fn externals(names: &[&str]) -> String {
    let mut text = "version = \"gitpile/1\"\n".to_string();
    for name in names {
        text.push_str(&format!(
            "\n[[nodes]]\ntype = \"external\"\nname = \"{name}\"\ntitle = \"the {name}\"\n"
        ));
    }
    text
}

/// What `pile` reads in a declaration file badly written: a node with no
/// type, one that claims to be a pile, one whose title is not text, a link
/// of a pile to itself, one whose ends are the wrong way round, and one
/// with a misspelled key.
const WRONG: &str = r#"version = "gitpile/1"

[[nodes]]
name = "typeless"

[[nodes]]
type = "pile"
name = "posing"

[[nodes]]
type = "external"
name = "counted"
title = 3

[[edges]]
type = "relies-on"
target = "@badtoml"
title = "relies on itself"

[[edges]]
type = "relies-on"
source = "external:git"
target = "@heading"
title = "goes the wrong way"

[[edges]]
type = "relies-on"
target = "@heading"
titel = "misspelled"
"#;

/// A diagram whose boxes stand for what they should not: a pile by another
/// name than its own, and a node no pile declares.
fn named() -> String {
    format!(
        r#"diagram dependency version=1 {{
  title "Named wrong"
  desc "One box names its pile wrong, and one stands for nothing."
  box outs pile:id="{}"
  box heading pile:id="{}"
  box nope pile:id="{}" pile:node-type=external
}}
"#,
        id_of("outer"),
        id_of("5"),
        id_of("a")
    )
}

/// A diagram that misses what its includes say it should show: a pile
/// that relies on `@heading`, and a link between two piles it draws.
fn misses() -> String {
    format!(
        r##"diagram dependency version=1 {{
  title "What relies on the heading"
  desc "The outer pile relies on the heading pile."
  box outer pile:id="{}"
  box heading pile:id="{}" focal=#true
  meta pile {{
    boxes {{
      include #"?- edge(_, Node, "relies-on", @heading)."#
    }}
    lines {{
      include #"?- edge(Edge, _, "relies-on", _)."#
    }}
  }}
}}
"##,
        id_of("outer"),
        id_of("5")
    )
}

/// A diagram that breaks no rule, in an order that makes its lines meet.
const HINTED: &str = r#"diagram architecture version=1 {
  title "How the parts of the blog talk to one another"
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

/// A repository with every finding doctor gives of a pile whose config
/// reads: nothing in it stops the other commands reading it. Among them
/// are the declaration files that sit on the edge of a pile's `.pile/`:
/// in a folder of it, under a `.pile/` inside it, with or without a
/// config, in a `.pile/` with no config, and beside a config nested in the
/// root pile's `.pile/`. Each declares a node named for where it sits, so
/// what reads it says whose it is.
fn ailing() -> Repo {
    let r = fresh();
    r.declare(".", "a", "top");
    r.intent(".", "The whole repository.\n");
    r.declare("nameless", "c", "");
    r.intent("nameless", "A pile with no name.\n");
    r.write("noconfig/.pile/intent.md", "Nothing declares this.\n");
    pile(&r, "outer", "outer");
    r.write(
        "outer/.pile/inner/.pile/config",
        "kind = gitpile\nversion = 1\nid = dddddddddddddddddddddddddddddddd\n",
    );
    r.write("outer/.pile/notes.md", "Kept by another program.\n");
    r.declare("twin1", "e", "twin-one");
    r.intent("twin1", "One twin.\n");
    r.declare("twin2", "e", "twin-two");
    r.intent("twin2", "The other twin.\n");
    pile(&r, "same1", "same");
    r.declare("same2", "f", "same");
    r.intent("same2", "The same name again.\n");
    r.declare("nointent", "1", "nointent");
    r.declare("empty", "2", "empty");
    r.intent("empty", "  \n");
    r.declare("question", "3", "question");
    r.intent("question", "<!-- Why is this a pile? -->\n");
    r.declare("unclosed", "4", "unclosed");
    r.intent("unclosed", "The unclosed.\n<!-- never closed\n");
    r.declare("heading", "5", "heading");
    r.intent("heading", "# heading\n\nThe heading pile.\n");
    r.declare("binary", "6", "binary");
    std::fs::write(r.path().join("binary/.pile/intent.md"), [0xff, 0xfe]).unwrap();
    pile(&r, "unmade", "unmade");
    r.write(".gitignore", "ign/\n");
    pile(&r, "ign/inner", "ignored");
    r.write("dotfile/.pile", "a file, not a directory\n");
    r.write("dotfile/x.txt", "x\n");
    pile(&r, "badtoml", "badtoml");
    r.write(
        "badtoml/.pile/links.toml",
        "version = \"gitpile/1\"\n[[edges]\ntype =\n",
    );
    r.write("badtoml/.pile/types.toml", TYPES);
    r.write(
        "badtoml/.pile/more.toml",
        &(relies_on(&[("@nobody", "relies on a pile that is not there")])
            + "\n[[edges]]\ntype = \"feeds\"\ntarget = \"@heading\"\ntitle = \"of a type nobody creates\"\n"),
    );
    r.write("badtoml/.pile/wrong.toml", WRONG);
    r.write(
        "badtoml/.pile/unversioned.toml",
        "[[nodes]]\ntype = \"external\"\nname = \"unversioned\"\n",
    );

    // The words the declarations use, and what is declared with them.
    r.write(
        "aux/words/.pile/config",
        &format!(
            "kind = auxiliary-gitpile\nversion = 1\nid = {}\nname = words\n",
            id_of("b")
        ),
    );
    r.intent("aux/words", "The words this repository uses.\n");
    r.write("aux/words/.pile/types.toml", TYPES);
    r.write(".pile/nodes.toml", &externals(&["git", "twice"]));
    r.write("heading/.pile/nodes.toml", &externals(&["twice"]));
    r.write(
        "outer/.pile/links.toml",
        &relies_on(&[
            ("@heading", "takes its headings from"),
            ("@question", "asks"),
        ]),
    );
    r.write(
        "question/.pile/links.toml",
        &relies_on(&[("@heading", "is answered under")]),
    );
    std::os::unix::fs::symlink(
        "../../aux/words/.pile/types.toml",
        r.path().join("nameless/.pile/linked.toml"),
    )
    .unwrap();

    // Declaration files on the edge of a pile's .pile/.
    r.write("outer/.pile/sub/links.toml", &externals(&["in-a-folder"]));
    r.write(
        "outer/.pile/in/.pile/links.toml",
        &externals(&["under-a-nested-pile-dir"]),
    );
    r.write(
        "outer/.pile/inner/.pile/links.toml",
        &externals(&["beside-a-nested-config"]),
    );
    r.write("noconfig/.pile/links.toml", &externals(&["with-no-config"]));
    r.write(
        ".pile/x/.pile/config",
        &format!("kind = gitpile\nversion = 1\nid = {}\n", id_of("9")),
    );
    r.write(".pile/x/.pile/links.toml", &externals(&["in-the-root-dir"]));

    // Intents that are not files.
    r.declare("linkedintent", "7", "linkedintent");
    std::os::unix::fs::symlink(
        "../../heading/.pile/intent.md",
        r.path().join("linkedintent/.pile/intent.md"),
    )
    .unwrap();
    r.declare("dirintent", "8", "dirintent");
    r.write(
        "dirintent/.pile/intent.md/text.md",
        "The intent, a level down.\n",
    );
    r.write(
        ".pile/diagrams/broken.diagram",
        "diagram dependency version=1 {\n  box a\n",
    );
    r.write(".pile/diagrams/stray.diagram", &services());
    r.write(".pile/diagrams/named.diagram", &named());
    r.write(".pile/diagrams/misses.diagram", &misses());
    r.write(".pile/diagrams/hinted.diagram", HINTED);
    r.write("noconfig/.pile/diagrams/lost.diagram", HINTED);

    // Another repository inside this one, committed as a gitlink.
    let inner = r.path().join("vendor/inner");
    std::fs::create_dir_all(&inner).unwrap();
    for args in [
        &["init", "-q", "-b", "main"][..],
        &["config", "user.name", "pile test"],
        &["config", "user.email", "test@example.com"],
        &["config", "commit.gpgsign", "false"],
    ] {
        assert!(
            command("git", &inner)
                .args(args)
                .status()
                .unwrap()
                .success()
        );
    }
    commit_staged(&inner, 0, "inner");
    commit(&r, 1, "declare the piles");

    std::fs::remove_dir_all(r.path().join("unmade/.pile")).unwrap();
    pile(&r, "uncommitted", "uncommitted");
    r
}

#[test]
fn an_ailing_repository_is_answered_as_pinned() {
    let r = ailing();
    let mut s = Session::new(&r);
    s.ask(&["doctor"]);
    s.ask(&["doctor", "--full"]);
    s.ask(&["doctor", "--diagrams"]);
    s.ask(&["list"]);
    s.ask(&["list", "--full"]);
    s.ask(&["list", "--tree"]);
    for p in [
        ":/nameless",
        "@outer",
        "@twin-one",
        "@same",
        "@nointent",
        "@badtoml",
        "@uncommitted",
    ] {
        s.ask(&["show", p]);
    }
    s.ask(&[
        "which",
        "noconfig/x",
        "outer/.pile/inner/.pile/config",
        "outer/.pile/notes.md",
        "unmade/a.txt",
        "ign/inner/x",
        "dotfile/x.txt",
        "vendor/inner",
        "outer/.pile/sub/links.toml",
        "outer/.pile/in/.pile/links.toml",
        "outer/.pile/inner/.pile/links.toml",
        "noconfig/.pile/links.toml",
        "noconfig/.pile/diagrams/lost.diagram",
        ".pile/x/.pile/config",
        ".pile/x/.pile/links.toml",
    ]);
    s.ask(&["files", "@top"]);
    s.ask(&["files", "@outer"]);
    s.ask(&["status"]);
    s.ask(&["status", "--all"]);
    s.ask(&["gitdiff", "HEAD~1", "HEAD"]);
    s.ask(&["log", "@outer"]);
    s.ask(&["query", "?- edge(E, Source, T, Target)."]);
    s.ask(&["query", "?- node(N, external, P)."]);
    s.ask(&["diagram", "list"]);
    s.ask(&["diagram", "render", "-o", "out/lost.html", "lost"]);
    s.ask(&["diagram", "render", "-o", "out/named.html", "named"]);
    s.ask(&["diagram", "render", "-o", "out/misses.html", "misses"]);
    hold("ailing", &s.out);
}

/// A repository whose configs cannot be read: one that does not parse, and
/// one that is a symbolic link. Every command but doctor refuses it.
fn unreadable() -> Repo {
    let r = fresh();
    r.declare(".", "a", "top");
    r.intent(".", "The whole repository.\n");
    r.write(
        "broken/.pile/config",
        "kind = gitpile\nversion = 1\nid = nothex\ncolour = blue\n",
    );
    r.intent("broken", "Broken.\n");
    commit(&r, 1, "declare");
    pile(&r, "real", "real");
    std::fs::create_dir_all(r.path().join("linked/.pile")).unwrap();
    std::os::unix::fs::symlink(
        "../../real/.pile/config",
        r.path().join("linked/.pile/config"),
    )
    .unwrap();
    r.intent("linked", "Linked.\n");
    r
}

#[test]
fn an_unreadable_repository_is_answered_as_pinned() {
    let r = unreadable();
    let mut s = Session::new(&r);
    s.ask(&["doctor"]);
    s.ask(&["doctor", "--full"]);
    s.ask(&["list"]);
    s.ask(&["show", "@top"]);
    s.ask(&["which", "broken/x"]);
    s.ask(&["status"]);
    s.ask(&["query", "?- edge(E, S, T, U)."]);
    s.ask(&["diagram", "list"]);
    s.ask_in("real", &["set", "name", "other"]);
    hold("unreadable", &s.out);
}

/// A repository that declares no pile at all.
#[test]
fn a_repository_with_no_pile_is_answered_as_pinned() {
    let r = fresh();
    r.write("src/main.rs", "fn main() {}\n");
    commit(&r, 1, "code");
    let mut s = Session::new(&r);
    s.ask(&["doctor"]);
    s.ask(&["list"]);
    s.ask(&["which", "src/main.rs"]);
    s.ask(&["status"]);
    s.ask(&["files"]);
    hold("none", &s.out);
}

/// A diagram of the top pile and `@lib`, titled.
fn both(title: &str) -> String {
    format!(
        r#"diagram dependency version=1 {{
  title "{title}"
  desc "The top pile and the library."
  box top pile:id="{}"
  box lib pile:id="{}"
  line top lib
}}
"#,
        id_of("a"),
        id_of("c")
    )
}

/// A config that does not read: it takes no key `colour`.
fn refused_config() -> String {
    format!(
        "kind = gitpile\nversion = 1\nid = {}\ncolour = blue\n",
        id_of("c")
    )
}

/// A repository whose `lib` config was refused at the last commit, and
/// reads in the working copy: every command that reads the revision too
/// is answered with it refused there. One diagram is edited since, and one
/// is not.
fn mended() -> Repo {
    let r = fresh();
    r.declare(".", "a", "top");
    r.intent(".", "The whole repository.\n");
    r.write("lib/.pile/config", &refused_config());
    r.intent("lib", "The library.\n");
    r.write("lib/a.txt", "a\n");
    r.write(".pile/diagrams/both.diagram", &both("Before"));
    r.write(".pile/diagrams/still.diagram", &both("Still"));
    commit(&r, 1, "declare");
    r.declare("lib", "c", "lib");
    r.write("lib/a.txt", "b\n");
    r.write(".pile/diagrams/both.diagram", &both("After"));
    r
}

#[test]
fn a_repository_refused_at_a_revision_and_read_now_is_answered_as_pinned() {
    let r = mended();
    let mut s = Session::new(&r);
    s.ask(&["show", "@lib"]);
    s.ask(&["show", "--at", "HEAD", "@top"]);
    s.ask(&["show", "--at", "HEAD", ":/lib"]);
    s.ask(&["gitdiff", "HEAD"]);
    s.ask(&["diagram", "list", "--since", "HEAD"]);
    s.ask(&[
        "diagram",
        "render",
        "--since",
        "HEAD",
        "-o",
        "out/both.html",
        "both",
    ]);
    s.ask(&[
        "diagram",
        "render",
        "--since",
        "HEAD",
        "-o",
        "out/still.html",
        "still",
    ]);
    hold("mended", &s.out);
}

/// A repository whose `lib` config reads at the last commit, and is
/// refused in the working copy.
fn spoiled() -> Repo {
    let r = fresh();
    r.declare(".", "a", "top");
    r.intent(".", "The whole repository.\n");
    r.declare("lib", "c", "lib");
    r.intent("lib", "The library.\n");
    r.write(".pile/diagrams/both.diagram", &both("Before"));
    commit(&r, 1, "declare");
    r.write("lib/.pile/config", &refused_config());
    r.write(".pile/diagrams/both.diagram", &both("After"));
    r
}

#[test]
fn a_repository_read_at_a_revision_and_refused_now_is_answered_as_pinned() {
    let r = spoiled();
    let mut s = Session::new(&r);
    s.ask(&["show", "--at", "HEAD", "@lib"]);
    s.ask(&[
        "diagram",
        "render",
        "--since",
        "HEAD",
        "-o",
        "out/both.html",
        "both",
    ]);
    s.ask_in("lib", &["set", "name", "other"]);
    r.write("fresh/a.txt", "a\n");
    s.ask_in("fresh", &["init"]);
    hold("spoiled", &s.out);
}

/// A repository with no commit at all, then a pile declared in it. It is
/// declared below the top, whose name the temporary directory chooses.
#[test]
fn a_repository_with_no_commit_is_answered_as_pinned() {
    let r = Repo::empty();
    r.write("src/main.rs", "fn main() {}\n");
    let mut s = Session::new(&r);
    s.ask(&["doctor"]);
    s.ask(&["list"]);
    s.ask(&["status"]);
    s.ask_in("src", &["init"]);
    s.ask(&["doctor"]);
    s.ask(&["list"]);
    s.ask(&["status"]);
    s.minted("src/.pile/config");
    hold("uncommitted", &s.out);
}

/// A central pile's config, covering path, and its intent, written by hand.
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
        &format!("The {name}.\n\nRead this pile to find out about {name}. Change it when {name} changes.\n"),
    );
}

/// A repository that declares some piles centrally: the top and `@db` in
/// the tree, and `@posts` and `@shared` in `.pile/piles/`, with the links,
/// types and a diagram kept in a central home. The working copy then
/// rewrites `@posts`'s intent and adds a file of its own. Last, a file is
/// written beside the central homes, in none of them.
fn centrally() -> Repo {
    let r = fresh();
    r.declare(".", "a", "top");
    r.intent(".", "The whole repository.\n");
    r.write(".pile/types.toml", TYPES);
    r.write(
        ".pile/config",
        &format!(
            "kind = auxiliary-gitpile\nversion = 1\nid = {}\nname = top\n",
            id_of("a")
        ),
    );
    central(&r, "posts", "posts", "services/posts");
    pile(&r, "services/posts/store", "db");
    central(&r, "shared", "shared", "shared");
    r.write("services/posts/src/main.rs", "fn main() {}\n");
    r.write(
        "services/posts/store/schema.sql",
        "create table posts ();\n",
    );
    r.write("shared/types.rs", "pub struct Post;\n");
    r.write(
        ".pile/piles/posts/links.toml",
        &relies_on(&[
            ("@db", "keeps every post in"),
            ("@shared", "takes its types from"),
        ]),
    );
    r.write(".pile/piles/posts/diagrams/services.diagram", &services());
    r.write(
        ".pile/piles/posts/notes.md",
        "Kept here by another program.\n",
    );
    commit(&r, 1, "declare the piles");

    r.write(
        ".pile/piles/posts/intent.md",
        "The posts, kept.\n\nRead this pile to find out about posts. Change it when posts change.\n",
    );
    r.write("services/posts/src/new.rs", "// new\n");
    r
}

#[test]
fn a_repository_declared_centrally_is_answered_as_pinned() {
    let r = centrally();
    let mut s = Session::new(&r);
    s.ask(&["doctor"]);
    s.ask(&["doctor", "--diagrams"]);
    s.ask(&["list"]);
    s.ask(&["list", "--tree"]);
    for p in ["@top", "@posts", "@db", "@shared"] {
        s.ask(&["show", p]);
    }
    s.ask(&[
        "which",
        "services/posts/src/main.rs",
        ":/.pile/piles/posts/links.toml",
        "shared/types.rs",
    ]);
    s.ask(&["files", "@top"]);
    s.ask(&["files", "@posts"]);
    s.ask(&["status", "--all"]);
    s.ask(&["log", "@posts"]);
    s.ask(&["log", "@top"]);
    s.ask(&["gitdiff", "HEAD"]);
    s.ask(&["query", "?- edge(E, Source, \"relies-on\", Target)."]);
    s.ask(&["diagram", "list"]);
    s.offered("@");

    // The commands that write, last.
    s.ask(&["set", "name", "articles", "@posts"]);
    s.ask(&["set", "in-repo-path", "shared", "@db"]);
    s.ask(&["set", "in-repo-path", "shared/", "@shared"]);
    r.write("tools/run.sh", "#!/bin/sh\n");
    s.ask_in("tools", &["init", "--central"]);
    s.ask_in("tools", &["init", "--central", "--set", "name=tools"]);
    s.ask(&["list"]);

    // Declared twice, then a path git moved, and then pointed at.
    r.declare("shared", "f", "");
    r.intent("shared", "Shared again.\n");
    s.ask(&["doctor"]);
    s.ask(&["list"]);
    std::fs::remove_dir_all(r.path().join("shared/.pile")).unwrap();
    r.git(&["mv", "shared", "common"]);
    r.write(".pile/piles/README", "The central piles.\n");
    s.ask(&["doctor"]);
    s.ask(&["set", "in-repo-path", "common", "@shared"]);
    s.ask(&["doctor"]);
    s.minted(".pile/piles/tools/config");
    hold("central", &s.out);
}
