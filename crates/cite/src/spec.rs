//! What of each language the item finder needs to know: how a declaration names itself, and what nests.

use tessera_grammars::Grammar;

/// How a declaration names itself.
#[derive(Clone, Copy)]
pub(crate) enum Name {
    /// The `name` field.
    Field,
    /// Every identifier child.
    Identifiers,
    /// The type an `impl` is for.
    ImplType,
    /// A C# field's declarator.
    CSharpField,
    /// A Markdown section: its heading.
    Heading,
}

/// What of a language the item finder needs to know.
pub(crate) struct Spec {
    pub(crate) grammar: Grammar,
    /// Declaration kinds, and how each names itself.
    pub(crate) names: &'static [(&'static str, Name)],
    /// Kinds that own members, so that `Owner.member` and the `::free` form mean something.
    pub(crate) owners: &'static [&'static str],
    /// The statement lists a statement sits in.
    pub(crate) lists: &'static [&'static str],
    /// The ways out of a function.
    pub(crate) exits: &'static [&'static str],
    /// The loops a `break` or a `continue` leaves.
    pub(crate) loops: &'static [&'static str],
    /// A nested function: what is inside is not the item's own way out.
    pub(crate) functions: &'static [&'static str],
    /// What the grammar calls a comment.
    pub(crate) comments: &'static [&'static str],
    /// Markdown: names are whole (a heading may hold dots), compared without emphasis marks and with spaces squeezed.
    pub(crate) plain: bool,
}

pub(crate) const NONE: &[&str] = &[];

pub(crate) const RUST: Spec = Spec {
    grammar: Grammar::Rust,
    names: &[
        ("function_item", Name::Field),
        ("struct_item", Name::Field),
        ("enum_item", Name::Field),
        ("union_item", Name::Field),
        ("trait_item", Name::Field),
        ("type_item", Name::Field),
        ("const_item", Name::Field),
        ("static_item", Name::Field),
        ("mod_item", Name::Field),
        ("macro_definition", Name::Field),
        ("impl_item", Name::ImplType),
    ],
    owners: &["impl_item", "trait_item"],
    lists: &["block", "declaration_list", "match_block", "source_file"],
    exits: &["return_expression", "break_expression", "continue_expression"],
    loops: &["for_expression", "while_expression", "loop_expression"],
    functions: &["function_item", "closure_expression"],
    comments: &["line_comment", "block_comment"],
    plain: false,
};

/// What JavaScript declares; TypeScript, a superset, adds to it (`TS_NAMES`).
pub(crate) const JS_NAMES: &[(&str, Name)] = &[
    ("function_declaration", Name::Field),
    ("generator_function_declaration", Name::Field),
    ("class_declaration", Name::Field),
    ("method_definition", Name::Field),
    ("variable_declarator", Name::Field),
];

/// What TypeScript and TSX declare, JavaScript's and the types besides.
pub(crate) const TS_NAMES: &[(&str, Name)] = &[
    ("function_declaration", Name::Field),
    ("generator_function_declaration", Name::Field),
    ("class_declaration", Name::Field),
    ("abstract_class_declaration", Name::Field),
    ("interface_declaration", Name::Field),
    ("type_alias_declaration", Name::Field),
    ("enum_declaration", Name::Field),
    ("internal_module", Name::Field),
    ("method_definition", Name::Field),
    ("abstract_method_signature", Name::Field),
    ("method_signature", Name::Field),
    ("public_field_definition", Name::Field),
    ("variable_declarator", Name::Field),
];

/// JavaScript, TypeScript and TSX: one family, the types being TypeScript's.
pub(crate) const fn js(grammar: Grammar) -> Spec {
    let typed = !matches!(grammar, Grammar::JavaScript);
    Spec {
        grammar,
        names: if typed { TS_NAMES } else { JS_NAMES },
        owners: if typed {
            &[
                "class_declaration",
                "abstract_class_declaration",
                "interface_declaration",
                "enum_declaration",
                "internal_module",
                "class",
            ]
        } else {
            &["class_declaration", "class"]
        },
        lists: if typed {
            &["statement_block", "class_body", "switch_body", "program", "object_type", "enum_body"]
        } else {
            &["statement_block", "class_body", "switch_body", "program"]
        },
        exits: &["return_statement", "throw_statement", "break_statement", "continue_statement"],
        loops: &["for_statement", "for_in_statement", "while_statement", "do_statement"],
        functions: &[
            "function_declaration",
            "function_expression",
            "arrow_function",
            "method_definition",
            "generator_function_declaration",
        ],
        comments: &["comment"],
        plain: false,
    }
}

pub(crate) const CSHARP: Spec = Spec {
    grammar: Grammar::CSharp,
    names: &[
        ("namespace_declaration", Name::Field),
        ("file_scoped_namespace_declaration", Name::Field),
        ("class_declaration", Name::Field),
        ("struct_declaration", Name::Field),
        ("interface_declaration", Name::Field),
        ("enum_declaration", Name::Field),
        ("record_declaration", Name::Field),
        ("method_declaration", Name::Field),
        ("constructor_declaration", Name::Field),
        ("property_declaration", Name::Field),
        ("delegate_declaration", Name::Field),
        ("local_function_statement", Name::Field),
        ("variable_declarator", Name::CSharpField),
    ],
    owners: &[
        "class_declaration",
        "struct_declaration",
        "interface_declaration",
        "record_declaration",
        "enum_declaration",
    ],
    lists: &[
        "block",
        "declaration_list",
        "switch_section",
        "compilation_unit",
        "enum_member_declaration_list",
    ],
    exits: &[
        "return_statement",
        "throw_statement",
        "throw_expression",
        "break_statement",
        "continue_statement",
        "yield_statement",
    ],
    loops: &["for_statement", "foreach_statement", "while_statement", "do_statement"],
    functions: &[
        "method_declaration",
        "local_function_statement",
        "lambda_expression",
        "anonymous_method_expression",
        "constructor_declaration",
    ],
    comments: &["comment"],
    plain: false,
};

pub(crate) const QUINT: Spec = Spec {
    grammar: Grammar::Quint,
    names: &[
        ("module_definition", Name::Field),
        ("operator_definition", Name::Field),
        ("value_definition", Name::Field),
        ("variable_declaration", Name::Field),
        ("constant_declaration", Name::Field),
        ("type_alias_declaration", Name::Field),
        ("assumption_declaration", Name::Field),
    ],
    owners: &["module_definition"],
    lists: &["source_file", "module_definition", "all_expression", "any_expression"],
    exits: NONE,
    loops: NONE,
    functions: NONE,
    comments: &["comment"],
    plain: false,
};

pub(crate) const TLAPLUS: Spec = Spec {
    grammar: Grammar::TlaPlus,
    names: &[
        ("module", Name::Field),
        ("operator_definition", Name::Field),
        ("function_definition", Name::Field),
        ("variable_declaration", Name::Identifiers),
        ("constant_declaration", Name::Identifiers),
    ],
    owners: &["module"],
    lists: &["source_file", "module"],
    exits: NONE,
    loops: NONE,
    functions: NONE,
    comments: &["comment", "block_comment"],
    plain: false,
};

pub(crate) const TYPESPEC: Spec = Spec {
    grammar: Grammar::TypeSpec,
    names: &[
        ("namespace_statement", Name::Field),
        ("model_statement", Name::Field),
        ("union_statement", Name::Field),
        ("scalar_statement", Name::Field),
        ("interface_statement", Name::Field),
        ("enum_statement", Name::Field),
        ("alias_statement", Name::Field),
        ("operation_statement", Name::Field),
        ("interface_member", Name::Field),
        ("enum_member", Name::Field),
        ("model_property", Name::Field),
    ],
    owners: &["namespace_statement", "interface_statement", "model_statement", "enum_statement"],
    lists: &["source_file", "namespace_statement", "interface_body", "enum_body"],
    exits: NONE,
    loops: NONE,
    functions: NONE,
    comments: &["single_line_comment", "multi_line_comment"],
    plain: false,
};

pub(crate) const LIKEC4: Spec = Spec {
    grammar: Grammar::LikeC4,
    names: &[
        ("specification_element_kind", Name::Field),
        ("specification_tag", Name::Field),
        ("specification_relationship_kind", Name::Field),
        ("specification_color", Name::Field),
        ("specification_deployment_node_kind", Name::Field),
        ("element", Name::Field),
        ("element_view", Name::Field),
        ("dynamic_view", Name::Field),
        ("deployment_view", Name::Field),
        ("deployment_node", Name::Field),
        ("deployed_instance", Name::Field),
        ("model_diff", Name::Field),
        ("global_predicate_group", Name::Field),
        ("global_dynamic_predicate_group", Name::Field),
        ("global_style", Name::Field),
        ("global_style_group", Name::Field),
    ],
    owners: &["element", "deployment_node", "model_diff"],
    lists: &[
        "source_file",
        "specification_rule",
        "model",
        "element_body",
        "extend_element_body",
        "model_views",
        "element_view_body",
        "dynamic_view_body",
        "deployment_view_body",
        "model_deployments",
        "deployment_node_body",
        "globals",
        "model_diff",
        "diff_add",
        "diff_remove",
        "diff_views",
    ],
    exits: NONE,
    loops: NONE,
    functions: NONE,
    comments: &["comment"],
    plain: false,
};

pub(crate) const MARKDOWN: Spec = Spec {
    grammar: Grammar::Markdown,
    names: &[("section", Name::Heading)],
    owners: &["section"],
    lists: &["document", "section"],
    exits: NONE,
    loops: NONE,
    functions: NONE,
    comments: NONE,
    plain: true,
};

/// A format whose files can be queried but holds no named items: only `query` reads it.
pub(crate) const fn bare(grammar: Grammar, comments: &'static [&'static str]) -> Spec {
    Spec {
        grammar,
        names: &[],
        owners: NONE,
        lists: NONE,
        exits: NONE,
        loops: NONE,
        functions: NONE,
        comments,
        plain: false,
    }
}

/// What the tool knows of a grammar's language.
pub(crate) fn of_grammar(grammar: Grammar) -> Spec {
    match grammar {
        Grammar::Rust => RUST,
        Grammar::CSharp => CSHARP,
        Grammar::Quint => QUINT,
        Grammar::TlaPlus => TLAPLUS,
        Grammar::TypeSpec => TYPESPEC,
        Grammar::LikeC4 => LIKEC4,
        Grammar::TypeScript | Grammar::Tsx | Grammar::JavaScript => js(grammar),
        Grammar::Markdown => MARKDOWN,
        Grammar::Json | Grammar::MarkdownInline => bare(grammar, NONE),
        _ => bare(grammar, &["comment"]),
    }
}

/// The languages whose items a reference can name.
pub(crate) fn item_spec(path: &str) -> Option<Spec> {
    let grammar = Grammar::of_path(path)?;
    matches!(
        grammar,
        Grammar::Rust
            | Grammar::CSharp
            | Grammar::Quint
            | Grammar::TlaPlus
            | Grammar::TypeSpec
            | Grammar::LikeC4
            | Grammar::TypeScript
            | Grammar::Tsx
            | Grammar::JavaScript
    )
    .then(|| of_grammar(grammar))
}

/// What a rule's `item` and `query` can read: the languages with items, Markdown by its block grammar, and the formats with no items.
pub(crate) fn queryable(path: &str) -> Option<Spec> {
    Grammar::of_path(path).map(of_grammar)
}

/// The node kinds and fields the code reads by name, apart from the tables: each is in `alignment`'s check, so one a grammar does not have is found.
pub(crate) mod named {
    pub(crate) const NAME: &str = "name";
    pub(crate) const TYPE: &str = "type";
    pub(crate) const HEADING_CONTENT: &str = "heading_content";
    pub(crate) const ROUTE_FIELDS: [&str; 4] = ["body", "consequence", "value", "alternative"];
    pub(crate) const IDENTIFIER: &str = "identifier";
    pub(crate) const IMPL_ITEM: &str = "impl_item";
    pub(crate) const MOD_ITEM: &str = "mod_item";
    pub(crate) const TRAIT_ITEM: &str = "trait_item";
    pub(crate) const ATTRIBUTE_ITEM: &str = "attribute_item";
    pub(crate) const LINE_COMMENT: &str = "line_comment";
    pub(crate) const BLOCK_COMMENT: &str = "block_comment";
    pub(crate) const MATCH_ARM: &str = "match_arm";
    pub(crate) const GENERIC_TYPE: &str = "generic_type";
    pub(crate) const SCOPED_TYPE_IDENTIFIER: &str = "scoped_type_identifier";
    pub(crate) const FIELD_DECLARATION: &str = "field_declaration";
    pub(crate) const VARIABLE_DECLARATOR: &str = "variable_declarator";
    pub(crate) const EXPORT_STATEMENT: &str = "export_statement";
    pub(crate) const ATX_HEADING: &str = "atx_heading";
    pub(crate) const SETEXT_HEADING: &str = "setext_heading";
}
