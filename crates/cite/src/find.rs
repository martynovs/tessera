//! Every item a file holds under a name.

use crate::Found;
use crate::declarations::tree_items;
use crate::markdown::markdown_items;
use crate::spec::item_spec;

/// Every item the file holds under `name`, or `None` where the tool cannot look inside such a file.
#[must_use]
pub fn items_in(path: &str, source: &str, name: &str, line: Option<&str>) -> Option<Vec<Found>> {
    if let Some(spec) = item_spec(path) {
        return tree_items(&spec, source, name, line);
    }
    if std::path::Path::new(path)
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("md"))
    {
        return Some(markdown_items(source, name, line));
    }
    None
}
