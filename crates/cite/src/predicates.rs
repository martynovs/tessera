//! Regex predicates, with the look-around that the rules write: `#match?` and `#not-match?` are run here, with `fancy-regex`, instead of by
//! tree-sitter's own regex engine, which has none.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use fancy_regex::Regex;
use tree_sitter::{Query, QueryMatch, QueryPredicateArg};

use crate::parse::ItemError;

thread_local! {
    static PATTERNS: RefCell<HashMap<String, Rc<Regex>>> = RefCell::new(HashMap::new());
}

/// The query with its regex predicates renamed, so that tree-sitter leaves them to us.
pub(crate) fn rewrite(query: &str) -> Cow<'_, str> {
    if query.contains("#match?") || query.contains("#not-match?") {
        Cow::Owned(query.replace("#match?", "#fmatch?").replace("#not-match?", "#not-fmatch?"))
    } else {
        Cow::Borrowed(query)
    }
}

/// A regex as JavaScript writes it, in the syntax of `fancy-regex`: `[^]` is any character there.
fn js_regex(source: &str) -> Cow<'_, str> {
    if source.contains("[^]") {
        Cow::Owned(source.replace("[^]", r"[\s\S]"))
    } else {
        Cow::Borrowed(source)
    }
}

fn pattern(source: &str) -> Option<Rc<Regex>> {
    if let Some(known) = PATTERNS.with(|patterns| patterns.borrow().get(source).cloned()) {
        return Some(known);
    }
    let compiled = Rc::new(Regex::new(&js_regex(source)).ok()?);
    PATTERNS.with(|patterns| patterns.borrow_mut().insert(source.to_owned(), Rc::clone(&compiled)));
    Some(compiled)
}

/// Whether every regex in the query's predicates is valid: a rule with a regex that does not compile is an error, never agreement.
pub(crate) fn validate(query: &Query, path: &str) -> Result<(), ItemError> {
    for index in 0..query.pattern_count() {
        for predicate in query.general_predicates(index) {
            if matches!(&*predicate.operator, "fmatch?" | "not-fmatch?")
                && let Some(QueryPredicateArg::String(source)) = predicate.args.get(1)
                && Regex::new(&js_regex(source)).is_err()
            {
                return Err(ItemError::Query(path.to_owned(), format!("invalid regex {source}")));
            }
        }
    }
    Ok(())
}

/// Whether a match satisfies the regex predicates of its pattern.
pub(crate) fn satisfied(query: &Query, found: &QueryMatch<'_, '_>, source: &str) -> bool {
    query.general_predicates(found.pattern_index).iter().all(|predicate| {
        let wanted = match &*predicate.operator {
            "fmatch?" => true,
            "not-fmatch?" => false,
            _ => return true,
        };
        let (Some(QueryPredicateArg::Capture(capture)), Some(QueryPredicateArg::String(source_pattern))) = (predicate.args.first(), predicate.args.get(1))
        else {
            return true;
        };
        let Some(regex) = pattern(source_pattern) else { return false };
        found.nodes_for_capture_index(*capture).all(|node| {
            let text = source.get(node.start_byte()..node.end_byte()).unwrap_or_default();
            regex.is_match(text).unwrap_or(false) == wanted
        })
    })
}
