//! Whether the node kinds and fields that the tables and the code name are the ones their grammars have. A name a grammar does not have
//! matches nothing and fails silently, so each is asked of its grammar: tree-sitter refuses a query that names a kind or a field it does not know,
//! or a field that kind cannot have.

use tessera_grammars::Grammar;
use tree_sitter::Query;

use crate::spec::{Name, named, of_grammar};

/// The node kinds and fields named by the language tables and by the code that a grammar does not have, each as a line to read. None is right.
#[must_use]
pub fn misalignments() -> Vec<String> {
    let mut found = Vec::new();
    for grammar in Grammar::ALL {
        let language = grammar.language();
        let spec = of_grammar(grammar);
        let mut ask = |what: &str, pattern: String| {
            if let Err(error) = Query::new(&language, &pattern) {
                found.push(format!("{grammar:?}: {what}: the grammar has no {}", error.message));
            }
        };
        for (kind, how) in spec.names {
            ask(&format!("{kind} (a declaration)"), format!("({kind})"));
            match how {
                Name::Field => ask(&format!("{kind}'s {} field", named::NAME), format!("({kind} {}: (_))", named::NAME)),
                Name::ImplType => ask(&format!("{kind}'s {} field", named::TYPE), format!("({kind} {}: (_))", named::TYPE)),
                Name::Identifiers | Name::CSharpField | Name::Heading => {}
            }
        }
        for (what, kinds) in [
            ("an owner", spec.owners),
            ("a statement list", spec.lists),
            ("a way out", spec.exits),
            ("a loop", spec.loops),
            ("a function", spec.functions),
            ("a comment", spec.comments),
        ] {
            for kind in kinds {
                ask(&format!("{kind} ({what})"), format!("({kind})"));
            }
        }
    }
    found.extend(read_by_the_code());
    found
}

/// The kinds and fields the code reads by name, each with the grammars it reads them in.
fn read_by_the_code() -> Vec<String> {
    let kinds = [
        (
            Grammar::Rust,
            &[named::IMPL_ITEM, named::MOD_ITEM, named::TRAIT_ITEM, named::ATTRIBUTE_ITEM][..],
        ),
        (
            Grammar::Rust,
            &[
                named::LINE_COMMENT,
                named::BLOCK_COMMENT,
                named::MATCH_ARM,
                named::GENERIC_TYPE,
                named::SCOPED_TYPE_IDENTIFIER,
            ][..],
        ),
        (Grammar::CSharp, &[named::FIELD_DECLARATION, named::VARIABLE_DECLARATOR][..]),
        (Grammar::TypeScript, &[named::VARIABLE_DECLARATOR, named::EXPORT_STATEMENT][..]),
        (Grammar::Tsx, &[named::VARIABLE_DECLARATOR, named::EXPORT_STATEMENT][..]),
        (Grammar::JavaScript, &[named::VARIABLE_DECLARATOR, named::EXPORT_STATEMENT][..]),
        (Grammar::TlaPlus, &[named::IDENTIFIER][..]),
        (Grammar::Markdown, &[named::ATX_HEADING, named::SETEXT_HEADING][..]),
    ];
    let mut found = Vec::new();
    for (grammar, names) in kinds {
        for kind in names {
            if Query::new(&grammar.language(), &format!("({kind})")).is_err() {
                found.push(format!("{grammar:?}: {kind} (read by the code) is not a node kind"));
            }
        }
    }
    let fields = [
        (Grammar::Markdown, named::ATX_HEADING, named::HEADING_CONTENT),
        (Grammar::Markdown, named::SETEXT_HEADING, named::HEADING_CONTENT),
        (Grammar::Rust, named::IMPL_ITEM, named::TYPE),
    ];
    for (grammar, kind, field) in fields {
        if Query::new(&grammar.language(), &format!("({kind} {field}: (_))")).is_err() {
            found.push(format!("{grammar:?}: {kind} has no {field} field"));
        }
    }
    let language = Grammar::Rust.language();
    for field in named::ROUTE_FIELDS {
        if language.field_id_for_name(field).is_none() {
            found.push(format!("Rust: no {field} field (read by the way to a line)"));
        }
    }
    found
}
