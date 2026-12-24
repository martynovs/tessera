//! The declarations of a file, found by its grammar, and the text of each as a reader takes it.

use crate::parse::{descendants_of, parse_kept};
use crate::route::route;
use crate::spec::{Name, Spec, item_spec, named, queryable};

use tessera_tidy::{same_plain, slice};
use tree_sitter::Node;

/// A comment, as the byte range it covers.
pub(crate) type Comment = (usize, usize);

/// Text without blank lines, indentation, trailing space and the comments the grammar finds. `from`..`to` is a range of `source`.
pub(crate) fn neat(source: &str, from: usize, to: usize, comments: &[Comment]) -> String {
    let mut text = String::new();
    let mut at = from;
    for &(start, end) in comments {
        if start < at || end > to {
            continue;
        }
        text.push_str(slice(source, at, start));
        at = end;
        // some grammars end a line comment after its newline: the line break stays
        if source.as_bytes().get(end.saturating_sub(1)) == Some(&b'\n') {
            text.push('\n');
        }
    }
    text.push_str(slice(source, at, to));
    text.split('\n').map(str::trim).filter(|line| !line.is_empty()).collect::<Vec<_>>().join("\n")
}

pub(crate) fn comments_of(spec: &Spec, root: Node<'_>) -> Vec<Comment> {
    descendants_of(root, spec.comments)
        .into_iter()
        .map(|node| (node.start_byte(), node.end_byte()))
        .collect()
}

/// The whole file as it is watched when a reference names no item.
#[must_use]
pub fn whole_file(path: &str, source: &str) -> Option<String> {
    let spec = item_spec(path)?;
    let tree = parse_kept(spec.grammar, source)?;
    Some(neat(source, 0, source.len(), &comments_of(&spec, tree.root_node())))
}

pub(crate) fn text_of<'a>(node: Node<'_>, source: &'a str) -> &'a str {
    slice(source, node.start_byte(), node.end_byte())
}

pub(crate) fn field_text<'a>(node: Node<'_>, name: &str, source: &'a str) -> Option<&'a str> {
    node.child_by_field_name(name).map(|child| text_of(child, source))
}

pub(crate) fn type_name<'a>(node: Option<Node<'_>>, source: &'a str) -> Option<&'a str> {
    let node = node?;
    let inner = node.child_by_field_name(named::TYPE).or_else(|| node.child_by_field_name(named::NAME));
    match inner {
        Some(inner) if inner.id() != node.id() && matches!(node.kind(), named::GENERIC_TYPE | named::SCOPED_TYPE_IDENTIFIER) => type_name(Some(inner), source),
        _ => Some(text_of(node, source)),
    }
}

/// What a declaration declares: one name, or several.
pub(crate) enum Names<'a> {
    One(&'a str),
    Many(Vec<&'a str>),
}

impl<'a> Names<'a> {
    pub(crate) fn iter(&self) -> impl Iterator<Item = &'a str> + '_ {
        match self {
            Self::One(name) => std::slice::from_ref(name).iter().copied(),
            Self::Many(names) => names.iter().copied(),
        }
    }

    pub(crate) fn first(&self) -> Option<&'a str> {
        self.iter().next()
    }
}

/// What a declaration declares: nothing, one name, or several. The names are slices of the source.
pub(crate) fn declared<'a>(spec: &Spec, node: Node<'_>, source: &'a str) -> Option<Names<'a>> {
    let (_, how) = spec.names.iter().find(|(kind, _)| *kind == node.kind())?;
    match how {
        Name::Field => field_text(node, named::NAME, source).map(Names::One),
        Name::Identifiers => {
            let mut cursor = node.walk();
            Some(Names::Many(
                node.named_children(&mut cursor)
                    .filter(|child| child.kind() == named::IDENTIFIER)
                    .map(|child| text_of(child, source))
                    .collect(),
            ))
        }
        Name::ImplType => type_name(node.child_by_field_name(named::TYPE), source).map(Names::One),
        Name::CSharpField => {
            let in_field = node
                .parent()
                .and_then(|parent| parent.parent())
                .is_some_and(|grand| grand.kind() == named::FIELD_DECLARATION);
            if !in_field {
                return None;
            }
            field_text(node, named::NAME, source)
                .or_else(|| node.named_child(0).map(|child| text_of(child, source)))
                .map(Names::One)
        }
        Name::Heading => {
            let mut cursor = node.walk();
            let line = node
                .named_children(&mut cursor)
                .find(|child| matches!(child.kind(), named::ATX_HEADING | named::SETEXT_HEADING))?;
            field_text(line, named::HEADING_CONTENT, source).map(Names::One)
        }
    }
}

/// The ancestors of a node, the root first.
pub(crate) fn ancestors(node: Node<'_>) -> Vec<Node<'_>> {
    let mut found = Vec::new();
    let mut parent = node.parent();
    while let Some(up) = parent {
        found.push(up);
        parent = up.parent();
    }
    found.reverse();
    found
}

/// The declaration as a reader takes it: its attributes and decorators, and the `export` it sits in.
pub(crate) fn whole(node: Node<'_>) -> Node<'_> {
    let mut outer = node;
    if node.kind() == named::VARIABLE_DECLARATOR
        && let Some(parent) = node.parent()
        && parent.kind().ends_with("declaration")
    {
        outer = parent;
    }
    match outer.parent() {
        Some(parent) if parent.kind() == named::EXPORT_STATEMENT => parent,
        _ => outer,
    }
}

pub(crate) fn attributes_of(node: Node<'_>) -> Vec<Node<'_>> {
    let mut found = Vec::new();
    let mut before = node.prev_named_sibling();
    while let Some(sibling) = before {
        if !matches!(sibling.kind(), named::ATTRIBUTE_ITEM | named::LINE_COMMENT | named::BLOCK_COMMENT) {
            break;
        }
        if sibling.kind() == named::ATTRIBUTE_ITEM {
            found.insert(0, sibling);
        }
        before = sibling.prev_named_sibling();
    }
    found
}

/// Calls `found(declaration, outer)` for each declaration of `name`: `outer` is the declaration as a reader takes it.
pub(crate) fn declarations_of<'tree>(spec: &Spec, root: Node<'tree>, source: &str, name: &str, found: &mut dyn FnMut(Node<'tree>, Node<'tree>)) {
    let wanted = if spec.plain {
        Wanted {
            free: false,
            last: name,
            owners: Vec::new(),
        }
    } else {
        wanted_of(name)
    };
    visit(spec, root, source, &wanted, found);
}

/// What a name asks for: its last part, the owners before it, and whether it is a free item (`::name`).
struct Wanted<'a> {
    free: bool,
    last: &'a str,
    owners: Vec<&'a str>,
}

fn wanted_of(name: &str) -> Wanted<'_> {
    let free = name.starts_with("::");
    let mut parts: Vec<&str> = name.trim_start_matches("::").split("::").flat_map(|part| part.split('.')).collect();
    let last = parts.pop().unwrap_or_default();
    Wanted { free, last, owners: parts }
}

fn visit<'tree>(spec: &Spec, node: Node<'tree>, source: &str, wanted: &Wanted<'_>, found: &mut dyn FnMut(Node<'tree>, Node<'tree>)) {
    let mut cursor = node.walk();
    let children: Vec<Node<'tree>> = node.named_children(&mut cursor).collect();
    for child in children {
        visit(spec, child, source, wanted, found);
    }
    let Some(declares) = declared(spec, node, source) else { return };
    let same = |declared_name: &str| {
        if spec.plain {
            same_plain(declared_name, wanted.last)
        } else {
            declared_name == wanted.last
        }
    };
    if !declares.iter().any(same) || node.kind() == named::IMPL_ITEM {
        return;
    }
    if !wanted.owners.is_empty() {
        let owner_names: Vec<&str> = ancestors(node)
            .into_iter()
            .filter(|ancestor| {
                spec.owners.contains(&ancestor.kind()) || ancestor.kind() == named::MOD_ITEM || ancestor.kind().ends_with("namespace_declaration")
            })
            .filter_map(|ancestor| declared(spec, ancestor, source).and_then(|names| names.first()))
            .collect();
        let skip = owner_names.len().saturating_sub(wanted.owners.len());
        if owner_names.len() < wanted.owners.len() || owner_names.iter().skip(skip).ne(wanted.owners.iter()) {
            return;
        }
    }
    if wanted.free && ancestors(node).iter().any(|ancestor| spec.owners.contains(&ancestor.kind())) {
        return;
    }
    found(node, whole(node));
}

pub(crate) fn tree_items(spec: &Spec, source: &str, name: &str, line: Option<&str>) -> Option<Vec<Found>> {
    let tree = parse_kept(spec.grammar, source)?;
    let root = tree.root_node();
    let comments = comments_of(spec, root);
    let mut items = Vec::new();
    declarations_of(spec, root, source, name, &mut |node, outer| {
        let mut prefix: Vec<Node<'_>> = ancestors(node)
            .into_iter()
            .filter(|ancestor| matches!(ancestor.kind(), named::IMPL_ITEM | named::MOD_ITEM | named::TRAIT_ITEM))
            .flat_map(attributes_of)
            .collect();
        prefix.extend(attributes_of(outer));
        let lead = prefix
            .iter()
            .map(|attribute| neat(source, attribute.start_byte(), attribute.end_byte(), &comments))
            .collect::<Vec<_>>()
            .join("\n");
        let body = neat(source, outer.start_byte(), outer.end_byte(), &comments);
        let text = if lead.is_empty() { body } else { format!("{lead}\n{body}") };
        let way = line.and_then(|line| route(outer, line, source, spec, &comments));
        items.push(Found {
            text,
            way: way.map(|way| if lead.is_empty() { way } else { format!("{lead}\n{way}") }),
        });
    });
    Some(items)
}

/// A declaration's place in its file.
#[derive(Clone, Copy, Debug)]
pub struct Region {
    /// Where it starts, in bytes.
    pub start: usize,
    /// Where it ends, in bytes.
    pub end: usize,
}

/// Whether this file's language has named items, in addition to queries.
#[must_use]
pub fn supports_items(path: &str) -> bool {
    queryable(path).is_some_and(|spec| !spec.names.is_empty())
}

/// Where each item `name` is in `source`, found by the grammar; `None` where the tool has none for such a file.
#[must_use]
pub fn regions_in(path: &str, source: &str, name: &str) -> Option<Vec<Region>> {
    let spec = queryable(path)?;
    let tree = parse_kept(spec.grammar, source)?;
    let mut regions = Vec::new();
    declarations_of(&spec, tree.root_node(), source, name, &mut |_, outer| {
        regions.push(Region {
            start: outer.start_byte(),
            end: outer.end_byte(),
        });
    });
    Some(regions)
}

/// An item's text; and, when a line was asked for, the way to that line (`None` where it cannot be followed).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// The text of the item.
    pub text: String,
    /// What decides whether the asked-for line runs.
    pub way: Option<String>,
}
