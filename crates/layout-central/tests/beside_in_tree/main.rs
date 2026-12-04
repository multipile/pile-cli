//! The central layout read beside the in-tree one, as a git repository is
//! read, where the two meet: the folder of the top's `.pile/` the central
//! layout reserves, a path homes of both declare, a key of one layout in a
//! config of the other, and a central folder moved onto an in-tree pile's
//! path. What the central layout finds on its own is tested in its src/,
//! with no other layout, and so is the in-tree layout in its crate, and
//! what crates/layout puts together, on layouts made up for its tests.

use layout::Layout;
use layout_central::Central;
use layout_in_tree::InTree;

/// The layouts of a git repository, in the order the command line asks
/// them.
const LAYOUTS: &[&dyn Layout] = &[&InTree, &Central];

const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

mod homes;
mod survey;
