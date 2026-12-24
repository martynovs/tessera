//! A file's syntax tree as an indented outline: what a query is written against.

use tessera_grammars::Grammar;
use tree_sitter::{Node, Point};

use crate::parse::{inline_ranges, parse_grammar};

/// What of a tree to show.
#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    /// Markdown only: the tree of the inline grammar (code spans, emphasis, links) instead of the block grammar.
    pub inline: bool,
    /// Also show the anonymous nodes (punctuation and keywords).
    pub anonymous: bool,
    /// The first line to show, counted from 1.
    pub from: Option<usize>,
    /// The last line to show, counted from 1.
    pub to: Option<usize>,
}

/// Why a file has no outline.
#[derive(Debug, thiserror::Error)]
pub enum OutlineError {
    /// No grammar reads this file.
    #[error("no grammar for {0}")]
    NoGrammar(String),
    /// The inline layer was asked for on a file that is not Markdown.
    #[error("{0}: only Markdown has an inline layer")]
    NoInlineLayer(String),
    /// The grammar could not be set on the parser, or the text could not be parsed.
    #[error("{0} could not be parsed")]
    Unparsable(String),
}

/// How long a node's text is shown before it is cut.
const SHOWN: usize = 70;

/// The outline of `source`, whose grammar is found by `path`: each node's type, its field name in its parent and the start of its text, with
/// the line it starts on.
///
/// # Errors
/// When no grammar reads `path`, when `inline` is asked for on a file that is not Markdown, or when the text does not parse.
pub fn outline(path: &str, source: &str, options: Options) -> Result<String, OutlineError> {
    let grammar = Grammar::of_path(path).ok_or_else(|| OutlineError::NoGrammar(path.to_owned()))?;
    if options.inline && grammar != Grammar::Markdown {
        return Err(OutlineError::NoInlineLayer(path.to_owned()));
    }
    let blocks = parse_grammar(grammar, source, &[]).ok_or_else(|| OutlineError::Unparsable(path.to_owned()))?;
    let window = Window {
        from: options.from.map_or(0, |line| line.saturating_sub(1)),
        to: options.to.map_or(usize::MAX, |line| line.saturating_sub(1)),
    };
    let mut rows = Vec::new();
    if options.inline {
        for range in inline_ranges(&blocks) {
            if window.excludes(range.start_point, range.end_point) {
                continue;
            }
            let tree = parse_grammar(Grammar::MarkdownInline, source, &[range]).ok_or_else(|| OutlineError::Unparsable(path.to_owned()))?;
            walk(
                tree.root_node(),
                None,
                0,
                &Walk {
                    source,
                    window,
                    anonymous: options.anonymous,
                },
                &mut rows,
            );
        }
    } else {
        walk(
            blocks.root_node(),
            None,
            0,
            &Walk {
                source,
                window,
                anonymous: options.anonymous,
            },
            &mut rows,
        );
    }
    Ok(rows.join("\n"))
}

/// The lines that are shown, counted from 0.
#[derive(Clone, Copy)]
struct Window {
    from: usize,
    to: usize,
}

impl Window {
    fn excludes(self, start: Point, end: Point) -> bool {
        end.row < self.from || start.row > self.to
    }
}

/// What a walk reads.
struct Walk<'a> {
    source: &'a str,
    window: Window,
    anonymous: bool,
}

fn walk(node: Node<'_>, field: Option<&str>, depth: usize, walk_of: &Walk<'_>, rows: &mut Vec<String>) {
    if walk_of.window.excludes(node.start_position(), node.end_position()) {
        return;
    }
    if node.is_named() || walk_of.anonymous {
        let text = collapse(node.utf8_text(walk_of.source.as_bytes()).unwrap_or_default());
        let shown = if node.child_count() == 0 || node.kind().contains("content") || node.kind() == "inline" {
            format!(" {}", json_string(&cut(&text)))
        } else {
            String::new()
        };
        let kind = if node.is_named() { node.kind().to_owned() } else { json_string(node.kind()) };
        let field = field.map_or_else(String::new, |name| format!("{name}: "));
        rows.push(format!("{:>5}  {}{field}({kind}){shown}", node.start_position().row + 1, "  ".repeat(depth)));
    }
    for index in 0..node.child_count() {
        if let Some(child) = node.child(index) {
            let field = node.field_name_for_child(index);
            walk(child, field, depth + 1, walk_of, rows);
        }
    }
}

/// Each run of whitespace as one space (the ends are not trimmed).
fn collapse(text: &str) -> String {
    let mut collapsed = String::with_capacity(text.len());
    let mut after_space = false;
    for character in text.chars() {
        if character.is_whitespace() {
            if !after_space {
                collapsed.push(' ');
            }
            after_space = true;
        } else {
            collapsed.push(character);
            after_space = false;
        }
    }
    collapsed
}

fn cut(text: &str) -> String {
    if text.chars().count() > SHOWN {
        format!("{}...", text.chars().take(SHOWN - 3).collect::<String>())
    } else {
        text.to_owned()
    }
}

fn json_string(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_default()
}
