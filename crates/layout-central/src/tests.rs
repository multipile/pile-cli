//! The central layout read on its own, as a repository that keeps every
//! pile centrally is read: its configs, its homes and the piles they
//! declare, and what its survey finds of them, from repositories held in
//! memory. Where it meets the in-tree layout, the folder it reserves in the
//! top's `.pile/`, a path a home of each declares, and a key of one in a
//! config of the other, is tested in tests/beside_in_tree.

use super::*;

mod homes;
mod survey;

const ID: &str = "9f8e7d6c5b4a39281706f5e4d3c2b1a0";

fn keys() -> Keys {
    layout::keys(&[&Central])
}

#[test]
fn a_central_config_reads_with_its_path_and_no_name() {
    let c = config::parse(
        render(config::KIND, ID, "/services/billing").as_bytes(),
        &keys(),
    )
    .unwrap();
    assert_eq!(c.name, "");
    assert_eq!(c.value(KEY_IN_REPO_PATH), Some("services/billing"));
    assert_eq!(c.at.get(KEY_IN_REPO_PATH).map(|p| p.line), Some(6));
    assert_eq!(central_path(&c), Ok("/services/billing".to_string()));
    assert!(!render(config::KIND, ID, "/a").contains("name ="));
    // Any value reads: whether it is a path is the layout's to say.
    let odd = config::parse(
        format!("kind = gitpile\nversion = 1\nid = {ID}\nin-repo-path = /x\n").as_bytes(),
        &keys(),
    )
    .unwrap();
    assert_eq!(odd.value(KEY_IN_REPO_PATH), Some("/x"));
    assert_eq!(central_path(&odd).unwrap_err().line, Some(4));
}

#[test]
fn an_unknown_key_is_refused_naming_the_central_key_too() {
    let body = format!("kind = gitpile\nversion = 1\nid = {ID}\ncolour = red\n");
    let err = config::parse(body.as_bytes(), &keys()).unwrap_err();
    assert_eq!(
        err.why,
        "line 4 names \"colour\", and a config holds only kind, version, id and name, or \
         in-repo-path in place of name for a pile declared centrally (pile guide \
         gitpile-layouts)"
    );
}

#[test]
fn an_in_repo_path_is_a_plain_path_inside_the_repository() {
    assert_eq!(
        in_repo_path("services/billing"),
        Ok("/services/billing".into())
    );
    assert_eq!(in_repo_path("a/"), Ok("/a".into()));
    assert_eq!(in_repo_path("a.pile/b"), Ok("/a.pile/b".into()));
    for (bad, says) in [
        ("", "is empty"),
        ("/a", "begins with /"),
        (":/a", "begins with :/"),
        ("a/../b", "climbs with .."),
        ("..", "climbs with .."),
        ("a//b", "empty or . segment"),
        ("./a", "empty or . segment"),
        ("a/.pile", "points into a .pile/"),
        (".pile/piles/x", "points into a .pile/"),
    ] {
        let why = in_repo_path(bad).unwrap_err();
        assert!(why.contains(says), "{bad:?}: {why}");
    }
}
