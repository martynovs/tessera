use std::collections::BTreeSet;

use globset::GlobBuilder;

use crate::SourceError;

/// A path with a part that starts with a dot is found by a glob only when the glob says so, as a scan of a directory does.
fn hidden(path: &str) -> bool {
    path.split('/').any(|part| part.starts_with('.'))
}

/// The paths among `paths` that any of `globs` names, sorted and without repeats. `*` stays inside a directory, `**` crosses them.
///
/// # Errors
/// When a glob is not valid.
pub fn matching(paths: &[String], globs: &[String]) -> Result<Vec<String>, SourceError> {
    let mut found = BTreeSet::new();
    for glob in globs {
        let matcher = GlobBuilder::new(glob)
            .literal_separator(true)
            .build()
            .map_err(|error| SourceError::Glob(glob.clone(), error))?
            .compile_matcher();
        let dotted = glob.starts_with('.') || glob.contains("/.");
        for path in paths {
            if matcher.is_match(path) && (dotted || !hidden(path)) {
                found.insert(path.clone());
            }
        }
    }
    Ok(found.into_iter().collect())
}
