use tree_sitter::Language;

/// A language whose files the tools can parse.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Grammar {
    /// Rust (`.rs`).
    Rust,
    /// TypeScript (`.ts`, `.mts`, `.cts`).
    TypeScript,
    /// TSX (`.tsx`).
    Tsx,
    /// JavaScript (`.js`, `.mjs`, `.cjs`, `.jsx`).
    JavaScript,
    /// C# (`.cs`).
    CSharp,
    /// Markdown's block grammar: sections, tables, lists and code blocks (`.md`).
    Markdown,
    /// Markdown's inline grammar: code spans, emphasis and links, run over the text of a block.
    MarkdownInline,
    /// TOML (`.toml`, `Cargo.lock`).
    Toml,
    /// YAML (`.yml`, `.yaml`).
    Yaml,
    /// JSON (`.json`).
    Json,
    /// SQL (`.sql`).
    Sql,
    /// A justfile (`justfile`, `.justfile`).
    Just,
    /// A Dockerfile (`Dockerfile`, `Dockerfile.*`, `*.Dockerfile`). A compose file is YAML, and is read by that grammar.
    Dockerfile,
    /// Bash (`.sh`).
    Bash,
    /// TLA+ (`.tla`).
    TlaPlus,
    /// Quint (`.qnt`).
    Quint,
    /// TypeSpec (`.tsp`).
    TypeSpec,
    /// `LikeC4` (`.c4`, `.likec4`).
    LikeC4,
}

impl Grammar {
    /// Every grammar, in the order a registry lists them.
    pub const ALL: [Self; 18] = [
        Self::Rust,
        Self::TypeScript,
        Self::Tsx,
        Self::JavaScript,
        Self::CSharp,
        Self::Markdown,
        Self::MarkdownInline,
        Self::Toml,
        Self::Yaml,
        Self::Json,
        Self::Sql,
        Self::Just,
        Self::Dockerfile,
        Self::Bash,
        Self::TlaPlus,
        Self::Quint,
        Self::TypeSpec,
        Self::LikeC4,
    ];

    /// The grammar of a file, by its whole name (`justfile`, `Cargo.lock`) and else by its extension; `None` for a file no grammar reads.
    #[must_use]
    pub fn of_path(path: &str) -> Option<Self> {
        let name = path.rsplit('/').next().unwrap_or(path);
        match name {
            "justfile" => return Some(Self::Just),
            "Cargo.lock" => return Some(Self::Toml),
            _ if name == "Dockerfile" || name.starts_with("Dockerfile.") => return Some(Self::Dockerfile),
            _ => {}
        }
        let (_, extension) = name.rsplit_once('.')?;
        Some(match extension {
            "rs" => Self::Rust,
            "ts" | "mts" | "cts" => Self::TypeScript,
            "tsx" => Self::Tsx,
            "js" | "mjs" | "cjs" | "jsx" => Self::JavaScript,
            "cs" => Self::CSharp,
            "md" => Self::Markdown,
            "toml" => Self::Toml,
            "yml" | "yaml" => Self::Yaml,
            "json" => Self::Json,
            "sql" => Self::Sql,
            "justfile" => Self::Just,
            "Dockerfile" | "dockerfile" => Self::Dockerfile,
            "sh" => Self::Bash,
            "tla" => Self::TlaPlus,
            "qnt" => Self::Quint,
            "tsp" => Self::TypeSpec,
            "c4" | "likec4" => Self::LikeC4,
            _ => return None,
        })
    }

    /// The tree-sitter language to parse with.
    #[must_use]
    pub fn language(self) -> Language {
        match self {
            Self::Rust => tree_sitter_rust::LANGUAGE.into(),
            Self::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            Self::Tsx => tree_sitter_typescript::LANGUAGE_TSX.into(),
            Self::JavaScript => tree_sitter_javascript::LANGUAGE.into(),
            Self::CSharp => tree_sitter_c_sharp::LANGUAGE.into(),
            Self::Markdown => tree_sitter_md::LANGUAGE.into(),
            Self::MarkdownInline => tree_sitter_md::INLINE_LANGUAGE.into(),
            Self::Toml => tree_sitter_toml_ng::LANGUAGE.into(),
            Self::Yaml => tree_sitter_yaml::LANGUAGE.into(),
            Self::Json => tree_sitter_json::LANGUAGE.into(),
            Self::Sql => tree_sitter_sequel::LANGUAGE.into(),
            Self::Just => codebook_tree_sitter_just::LANGUAGE.into(),
            Self::Dockerfile => tree_sitter_containerfile::LANGUAGE.into(),
            Self::Bash => tree_sitter_bash::LANGUAGE.into(),
            Self::TlaPlus => tree_sitter_tlaplus::LANGUAGE.into(),
            Self::Quint => tree_sitter_quint::LANGUAGE.into(),
            Self::TypeSpec => tree_sitter_typespec::LANGUAGE.into(),
            Self::LikeC4 => tree_sitter_likec4::LANGUAGE.into(),
        }
    }
}
