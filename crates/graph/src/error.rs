use tessera_cite::ItemError;
use tessera_corpus::SourceError;

/// Why a rule could not be run.
#[derive(Debug, thiserror::Error)]
pub enum GraphError {
    /// No grammar reads the file, so what the rule asks of it cannot be done.
    #[error("{path}: no grammar for this file, so `{what}` cannot be found")]
    NoGrammar {
        /// The file.
        path: String,
        /// What the rule asked for.
        what: String,
    },
    /// `from` and `to` were used on a file that has a grammar.
    #[error("{0}: has a grammar, so cut it with `item`, not `from`/`to`")]
    CutByGrammar(String),
    /// `take` with a query needs `in`.
    #[error("{0}: `take` with a query needs `in: <capture>` naming a capture the query makes")]
    TakeNeedsIn(String),
    /// A regex is not valid, or ran away.
    #[error("the regex {pattern}: {message}")]
    Regex {
        /// The regex.
        pattern: String,
        /// What is wrong.
        message: String,
    },
    /// A query or an item could not be read.
    #[error(transparent)]
    Item(#[from] ItemError),
    /// A glob is not valid.
    #[error(transparent)]
    Source(#[from] SourceError),
    /// A rule says something other than exactly one of `same`, `within` and `count`, or the wrong number of sides.
    #[error("rule \"{name}\": {why}")]
    Rule {
        /// The rule.
        name: String,
        /// What is wrong.
        why: String,
    },
    /// A selector has incompatible keys or does not capture text.
    #[error("selector: {0}")]
    Selector(String),
    /// The graph or a shape's query failed.
    #[error("the graph: {0}")]
    Store(String),
    /// A shape's query could not be run.
    #[error("shape {shape}: {message}")]
    BrokenShape {
        /// The shape.
        shape: String,
        /// What is wrong.
        message: String,
    },
}
