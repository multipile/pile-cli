//! Where git's moves of files say a folder went. How the storage's history
//! is followed is tested through the survey, in the layout's own tests.

use super::*;

#[test]
fn a_folder_s_files_moved_together_say_where_the_folder_went() {
    // Each file as far below the new folder as it was below the old.
    assert_eq!(
        moved_folder(
            "/services/billing",
            &[
                ("/services/billing/pay.rs", "/apps/pay/pay.rs"),
                ("/services/billing/src/a.rs", "/apps/pay/src/a.rs"),
                ("/web/index.html", "/site/index.html"),
            ]
        )
        .as_deref(),
        Some("/apps/pay")
    );
    // A file renamed as it moved says no place, and is under the one the
    // others say.
    assert_eq!(
        moved_folder(
            "/a",
            &[("/a/x/f.rs", "/b/x/f.rs"), ("/a/README", "/b/README.md")]
        )
        .as_deref(),
        Some("/b")
    );
    // Not merely what the new paths have in common: one file moved deeper
    // still says the folder, and not the folder below it.
    assert_eq!(
        moved_folder("/a", &[("/a/x/f.rs", "/b/c/x/f.rs")]).as_deref(),
        Some("/b/c")
    );
    // A path that only begins as old does is not under it.
    assert_eq!(moved_folder("/a", &[("/ab/f", "/c/f")]), None);
}

#[test]
fn a_folder_split_moved_to_the_top_or_not_moved_says_no_place() {
    // Split in two.
    assert_eq!(
        moved_folder("/a", &[("/a/f", "/b/f"), ("/a/g", "/c/g")]),
        None
    );
    // One file says a place, and another moved outside it.
    assert_eq!(
        moved_folder("/a", &[("/a/f", "/b/f"), ("/a/g", "/c/h")]),
        None
    );
    // To the top, which a central pile cannot cover.
    assert_eq!(moved_folder("/a", &[("/a/f", "/f")]), None);
    // Renamed as they moved, every one: nothing says where the folder is.
    assert_eq!(moved_folder("/a", &[("/a/f", "/b/g")]), None);
    assert_eq!(moved_folder("/a", &[]), None);
}
