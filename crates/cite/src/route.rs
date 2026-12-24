//! What decides whether a line of an item runs: the way to it.

use crate::declarations::{Comment, ancestors, neat};
use crate::parse::descendants_of;
use crate::spec::{Spec, named};
use tessera_tidy::count_occurrences;
use tree_sitter::Node;

/// The text up to where a construct's body, branch or value begins: the part that decides when it applies.
pub(crate) fn header_end(node: Node<'_>, spec: &Spec) -> usize {
    for name in named::ROUTE_FIELDS {
        if let Some(part) = node.child_by_field_name(name)
            && part.start_byte() > node.start_byte()
        {
            return part.start_byte();
        }
    }
    let mut cursor = node.walk();
    let list = node.named_children(&mut cursor).find(|child| spec.lists.contains(&child.kind()));
    list.map_or(node.end_byte(), |list| list.start_byte())
}

/// Everything in `item` that `line` could be: the innermost nodes whose own text holds it.
pub(crate) fn containing<'tree>(item: Node<'tree>, line: &str, source: &str, comments: &[Comment]) -> Vec<Node<'tree>> {
    fn walk<'tree>(node: Node<'tree>, line: &str, source: &str, comments: &[Comment], found: &mut Vec<Node<'tree>>) {
        let holds = |node: Node<'_>| count_occurrences(&neat(source, node.start_byte(), node.end_byte(), comments), line) > 0;
        if !holds(node) {
            return;
        }
        let mut cursor = node.walk();
        let inside: Vec<Node<'tree>> = node.named_children(&mut cursor).filter(|child| holds(*child)).collect();
        if inside.is_empty() {
            found.push(node);
        } else {
            for child in inside {
                walk(child, line, source, comments, found);
            }
        }
    }
    let mut found = Vec::new();
    walk(item, line, source, comments, &mut found);
    found
}

/// What decides whether `line` runs: the declaration, the headers of what is around it, the statement, and each earlier way out.
pub(crate) fn route(item: Node<'_>, line: &str, source: &str, spec: &Spec, comments: &[Comment]) -> Option<String> {
    let holders = containing(item, line, source, comments);
    let [holder] = holders.as_slice() else { return None };
    // climb to the statement: the child of a statement list or a match arm
    let mut statement = *holder;
    while let Some(parent) = statement.parent() {
        if statement.id() == item.id() || spec.lists.contains(&parent.kind()) || statement.kind() == named::MATCH_ARM || parent.id() == item.id() {
            break;
        }
        statement = parent;
    }
    let around: Vec<Node<'_>> = ancestors(statement)
        .into_iter()
        .filter(|node| node.start_byte() >= item.start_byte() && node.id() != item.id())
        .collect();
    let mut kept: Vec<(usize, usize)> = Vec::new();
    // the signature: from the start to where the body begins
    kept.push((item.start_byte(), header_end(item, spec)));
    for node in &around {
        if !spec.lists.contains(&node.kind()) {
            kept.push((node.start_byte(), header_end(*node, spec)));
        }
    }
    kept.push((statement.start_byte(), statement.end_byte()));
    // earlier ways out, with the conditions around them
    let loops_around: Vec<usize> = around.iter().filter(|node| spec.loops.contains(&node.kind())).map(Node::id).collect();
    for exit in descendants_of(item, spec.exits) {
        if exit.end_byte() > statement.start_byte() || exit.start_byte() < item.start_byte() {
            continue;
        }
        let chain = ancestors(exit);
        if chain.iter().any(|node| spec.functions.contains(&node.kind()) && node.id() != item.id()) {
            continue;
        }
        let jumps = exit.kind().starts_with("break") || exit.kind().starts_with("continue");
        if jumps && !chain.iter().any(|node| loops_around.contains(&node.id())) {
            continue;
        }
        for node in &chain {
            if node.start_byte() > item.start_byte() && !spec.lists.contains(&node.kind()) && node.id() != item.id() {
                kept.push((node.start_byte(), header_end(*node, spec)));
            }
        }
        kept.push((exit.start_byte(), exit.end_byte()));
    }
    kept.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
    kept.dedup();
    // a range inside another is already shown
    let mut shown: Vec<(usize, usize)> = Vec::new();
    for range in kept {
        if !shown.iter().any(|&(a, b)| range.0 >= a && range.1 <= b && range != (a, b)) {
            shown.push(range);
        }
    }
    Some(
        shown
            .into_iter()
            .map(|(a, b)| neat(source, a, b, comments))
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
    )
}
