//! The tree-sitter grammar of dockerfile, vendored: `grammar/src` is the upstream's generated parser (see `UPSTREAM`).
#![expect(
    unsafe_code,
    reason = "the generated parser is C: this is its one entry point, which tree-sitter documents as safe to call"
)]

use tree_sitter_language::LanguageFn;

unsafe extern "C" {
    fn tree_sitter_dockerfile() -> *const ();
}

/// The language of dockerfile.
// SAFETY: the function is the generated parser's entry point, which takes nothing and returns a pointer to a static language.
pub const LANGUAGE: LanguageFn = unsafe { LanguageFn::from_raw(tree_sitter_dockerfile) };
