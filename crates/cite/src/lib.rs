//! Finding what a reference points at, and what a query captures, in the text of a file: tree-sitter, with no input or output.

mod alignment;
mod declarations;
mod find;
mod markdown;
mod outline;
mod parse;
mod predicates;
mod query;
mod route;
mod spec;

pub use alignment::misalignments;
pub use declarations::{Found, Region, regions_in, supports_items, whole_file};
pub use find::items_in;
pub use outline::{Options, OutlineError, outline};
pub use parse::{ItemError, release_trees};
pub use query::{Captured, query_in};
