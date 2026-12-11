//! What a tree-sitter query captures.

use crate::Region;
use crate::declarations::text_of;
use crate::parse::{ItemError, compile, inline_kept, parse_kept};
use crate::predicates::satisfied;
use crate::spec::queryable;
use std::collections::HashMap;

use streaming_iterator::StreamingIterator;
use tessera_grammars::Grammar;
use tessera_tidy::from_offset;
use tree_sitter::{Node, QueryCursor, Tree};

/// A captured node's text; a code span's is what is between its backticks (one space inside each end is not part of it), a string's what is
/// between its quotes.
pub(crate) fn captured_text(node: Node<'_>, source: &str) -> String {
    let text = text_of(node, source);
    match node.kind() {
        "code_span" => {
            let ticks = text.chars().take_while(|character| *character == '`').count();
            let inner = from_offset(text, ticks);
            let inner = inner.strip_prefix(' ').unwrap_or(inner);
            let inner = inner.trim_end_matches('`');
            inner.strip_suffix(' ').unwrap_or(inner).to_owned()
        }
        "string" => {
            let mut chars = text.chars();
            match (chars.next(), chars.next_back()) {
                (Some(open @ ('"' | '\'')), Some(close)) if open == close => chars.as_str().to_owned(),
                _ => text.to_owned(),
            }
        }
        _ => text.to_owned(),
    }
}

/// What a tree-sitter query captured in one match: each capture by name (the text of the node), and where its first node starts.
#[derive(Clone, Debug)]
pub struct Captured {
    /// The captures by name; a name captured twice keeps the later.
    pub captures: HashMap<String, String>,
    /// Where the match's first node starts, in bytes.
    pub at: usize,
    /// The byte range spanned by the captured nodes, if the pattern has captures.
    pub region: Option<Region>,
}

/// Runs a tree-sitter query over a file, or only over `within` (a region of it), and says what each match captured. `None` where the tool has no
/// grammar for such a file; a query the grammar rejects is an error.
///
/// # Errors
/// When the grammar rejects the query, or the inline layer is asked for on a file that is not Markdown.
pub fn query_in(path: &str, source: &str, query: &str, within: Option<Region>, inline: bool) -> Result<Option<Vec<Captured>>, ItemError> {
    let Some(spec) = queryable(path) else { return Ok(None) };
    if inline && spec.grammar != Grammar::Markdown {
        return Err(ItemError::NoInlineLayer(path.to_owned()));
    }
    let blocks_tree = parse_kept(spec.grammar, source).ok_or_else(|| ItemError::Unparsable(path.to_owned()))?;
    let compiled = compile(if inline { Grammar::MarkdownInline } else { spec.grammar }, query, path)?;
    let mut found = Vec::new();
    let mut run = |tree: &Tree| {
        let mut cursor = QueryCursor::new();
        if let Some(region) = within {
            cursor.set_containing_byte_range(region.start..region.end);
        }
        let names = compiled.capture_names();
        let mut matches = cursor.matches(&compiled, tree.root_node(), source.as_bytes());
        while let Some(found_match) = matches.next() {
            if !satisfied(&compiled, found_match, source) {
                continue;
            }
            let mut captures = HashMap::new();
            let mut at = usize::MAX;
            let mut end = 0;
            for capture in found_match.captures() {
                if let Some(name) = names.get(capture.index as usize) {
                    captures.insert((*name).to_owned(), captured_text(capture.node, source));
                }
                at = at.min(capture.node.start_byte());
                end = end.max(capture.node.end_byte());
            }
            let region = (at <= end).then_some(Region { start: at, end });
            found.push(Captured { captures, at, region });
        }
    };
    if !inline {
        run(&blocks_tree);
        return Ok(Some(found));
    }
    // each paragraph, heading and table cell is read by the inline grammar on its own, as an editor does: a backtick at the end of one must not
    // pair with one at the start of the next
    let trees = inline_kept(source, &blocks_tree).ok_or_else(|| ItemError::Unparsable(path.to_owned()))?;
    for (tree, range) in trees.iter() {
        if within.is_some_and(|region| range.end_byte <= region.start || range.start_byte >= region.end) {
            continue;
        }
        run(tree);
    }
    Ok(Some(found))
}
