//! Small text helpers: lines, whitespace, comments, and where a line stands in a longer text.

mod blocks;
mod comments;
mod lines;
mod occurrences;

pub use blocks::blocks;
pub use comments::{tidy, without_comments};
pub use lines::{from_offset, is_word, line_starts, same_plain, slice, split_lines, squash};
pub use occurrences::{LARGE, count_occurrences};
