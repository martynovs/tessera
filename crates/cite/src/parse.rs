//! Parsing, and keeping what is parsed: a rule run reads one file with hundreds of queries, so a file is parsed once while its tree is kept.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

use tessera_grammars::Grammar;
use tree_sitter::{Node, Parser, Query, Range, Tree};

/// How many trees are kept at once.
const KEPT_TREES: usize = 16;

/// The trees kept, by grammar and the hash of the text, and the order they were made in.
type Kept = (HashMap<(Grammar, u64), Rc<Tree>>, VecDeque<(Grammar, u64)>);
/// The trees of the inline grammar of a Markdown text, each with the range it covers.
type Inline = Rc<Vec<(Tree, Range)>>;

thread_local! {
    static PARSERS: RefCell<HashMap<Grammar, Parser>> = RefCell::new(HashMap::new());
    static TREES: RefCell<Kept> = RefCell::new((HashMap::new(), VecDeque::new()));
    static INLINE_TREES: RefCell<HashMap<u64, Inline>> = RefCell::new(HashMap::new());
    static QUERIES: RefCell<HashMap<Grammar, HashMap<String, Rc<Query>>>> = RefCell::new(HashMap::new());
}

pub(crate) fn digest(text: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

/// `source` parsed by `grammar`, over `ranges` alone when there are any (how an editor injects one language into another).
pub(crate) fn parse_grammar(grammar: Grammar, source: &str, ranges: &[Range]) -> Option<Tree> {
    PARSERS.with(|parsers| {
        let mut parsers = parsers.borrow_mut();
        if let std::collections::hash_map::Entry::Vacant(slot) = parsers.entry(grammar) {
            let mut parser = Parser::new();
            parser.set_language(&grammar.language()).ok()?;
            slot.insert(parser);
        }
        let parser = parsers.get_mut(&grammar)?;
        parser.set_included_ranges(ranges).ok()?;
        parser.parse(source, None)
    })
}

/// The tree of a file, parsed once while the trees are kept (a rule run reads one file with hundreds of queries).
pub(crate) fn parse_kept(grammar: Grammar, source: &str) -> Option<Rc<Tree>> {
    let key = (grammar, digest(source));
    if let Some(tree) = TREES.with(|trees| trees.borrow().0.get(&key).cloned()) {
        return Some(tree);
    }
    let tree = Rc::new(parse_grammar(grammar, source, &[])?);
    TREES.with(|trees| {
        let (kept, order) = &mut *trees.borrow_mut();
        kept.insert(key, Rc::clone(&tree));
        order.push_back(key);
        // a few files at a time: the files a rule reads one after the other, and the ones a statement cites again and again
        while order.len() > KEPT_TREES {
            if let Some(oldest) = order.pop_front() {
                kept.remove(&oldest);
            }
        }
    });
    Some(tree)
}

/// Markdown's inline trees, one for each paragraph, heading and table cell of the file.
pub(crate) fn inline_kept(source: &str, blocks: &Tree) -> Option<Rc<Vec<(Tree, Range)>>> {
    let key = digest(source);
    if let Some(trees) = INLINE_TREES.with(|trees| trees.borrow().get(&key).cloned()) {
        return Some(trees);
    }
    let mut trees = Vec::new();
    for range in inline_ranges(blocks) {
        trees.push((parse_grammar(Grammar::MarkdownInline, source, &[range])?, range));
    }
    let trees = Rc::new(trees);
    INLINE_TREES.with(|kept| kept.borrow_mut().insert(key, Rc::clone(&trees)));
    Some(trees)
}

/// Frees every tree kept by queries.
pub fn release_trees() {
    TREES.with(|trees| {
        let (kept, order) = &mut *trees.borrow_mut();
        kept.clear();
        order.clear();
    });
    INLINE_TREES.with(|trees| trees.borrow_mut().clear());
}

/// A rule's query is compiled once, not once for each file it reads.
pub(crate) fn compile(grammar: Grammar, query: &str, path: &str) -> Result<Rc<Query>, ItemError> {
    if let Some(known) = QUERIES.with(|queries| queries.borrow().get(&grammar).and_then(|by_text| by_text.get(query)).cloned()) {
        return Ok(known);
    }
    let compiled = Query::new(&grammar.language(), &crate::predicates::rewrite(query)).map_err(|error| ItemError::Query(path.to_owned(), error.to_string()))?;
    crate::predicates::validate(&compiled, path)?;
    let compiled = Rc::new(compiled);
    QUERIES.with(|queries| queries.borrow_mut().entry(grammar).or_default().insert(query.to_owned(), Rc::clone(&compiled)));
    Ok(compiled)
}

/// Why a file could not be read by a grammar.
#[derive(Debug, thiserror::Error)]
pub enum ItemError {
    /// The grammar rejects the query.
    #[error("{0}: the grammar rejects the query: {1}")]
    Query(String, String),
    /// Only Markdown has an inline layer.
    #[error("{0}: only Markdown has an inline layer")]
    NoInlineLayer(String),
    /// The text could not be parsed.
    #[error("{0} could not be parsed")]
    Unparsable(String),
}

/// The places Markdown's inline grammar reads: the text of paragraphs and headings, and each table cell (which the block tree gives no `inline`
/// node).
pub fn inline_ranges(blocks: &Tree) -> Vec<Range> {
    let mut ranges = descendants_of(blocks.root_node(), &["inline", "pipe_table_cell"])
        .into_iter()
        .map(|node| node.range())
        .collect::<Vec<_>>();
    ranges.sort_by_key(|range| range.start_byte);
    ranges
}

/// Every node under `root` (itself included) whose kind is one of `kinds`.
pub(crate) fn descendants_of<'tree>(root: Node<'tree>, kinds: &[&str]) -> Vec<Node<'tree>> {
    let mut found = Vec::new();
    let mut pending = vec![root];
    let mut cursor = root.walk();
    while let Some(node) = pending.pop() {
        if kinds.contains(&node.kind()) {
            found.push(node);
        }
        pending.extend(node.children(&mut cursor));
    }
    found.sort_by_key(Node::start_byte);
    found
}
