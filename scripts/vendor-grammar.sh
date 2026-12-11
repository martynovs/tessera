#!/usr/bin/env bash
# Vendor a tree-sitter grammar as the crate `crates/grammar-<name>`: its generated parser (and scanner), its licence, and where it came from.
# Refreshing is the same command, with the commit to move to.
#   vendor-grammar.sh <name> <repository-url> <commit> <licence> [subdirectory-of-the-grammar]
set -euo pipefail
name=$1 repository=$2 commit=$3 licence=$4 subdirectory=${5:-.}
crate=crates/grammar-$name
scratch=tmp/grammars/$name

mkdir -p tmp/grammars
if [ ! -d "$scratch/.git" ]; then git clone -q "$repository" "$scratch"; fi
git -C "$scratch" fetch -q origin
git -C "$scratch" checkout -q "$commit"
from=$scratch/$subdirectory

mkdir -p "$crate/src"
find "$crate/grammar" -mindepth 0 -maxdepth 0 -exec rm -rf {} + 2>/dev/null || true
mkdir -p "$crate/grammar"
cp -R "$from/src" "$crate/grammar/src"
find "$crate/grammar/src" \( -name grammar.json -o -name node-types.json \) -delete
cp "$from/LICENSE" "$crate/LICENSE" 2>/dev/null || cp "$scratch/LICENSE" "$crate/LICENSE"
# Apache-2.0 asks for the upstream NOTICE to travel with the code
for notice in "$from/NOTICE" "$scratch/NOTICE"; do if [ -f "$notice" ]; then cp "$notice" "$crate/NOTICE"; break; fi; done
printf 'repository: %s\ncommit: %s\nlicense: %s\nrefresh: just vendor-grammar %s %s %s %s\n' \
    "$repository" "$(git -C "$scratch" rev-parse --short "$commit")" "$licence" "$name" "$repository" "$commit" "$licence" > "$crate/UPSTREAM"

if [ ! -f "$crate/Cargo.toml" ]; then
    cat > "$crate/Cargo.toml" <<TOML
[package]
name = "grammar-$name"
description = "The tree-sitter grammar of $name, vendored (see UPSTREAM)."
edition.workspace = true
rust-version.workspace = true
version.workspace = true
license = "$licence"
publish.workspace = true
build = "build.rs"

[dependencies]
tree-sitter-language = "0.1"

[build-dependencies]
cc = "1"

[lints]
workspace = true
TOML
    cat > "$crate/build.rs" <<RUST
//! Compiles the vendored parser (and its scanner, when it has one).

use std::path::Path;

fn main() {
    let src = Path::new("grammar/src");
    let mut build = cc::Build::new();
    build.std("c11").include(src).warnings(false).file(src.join("parser.c"));
    // MSVC reads the C11 these parsers are written in only with its own switches: <stdatomic.h> is still experimental there
    if build.get_compiler().is_like_msvc() {
        build.flag("/experimental:c11atomics");
    }
    if src.join("scanner.c").exists() {
        build.file(src.join("scanner.c"));
    }
    build.compile("tree-sitter-$name");
    println!("cargo:rerun-if-changed=grammar/src");
}
RUST
    cat > "$crate/src/lib.rs" <<RUST
//! The tree-sitter grammar of $name, vendored: \`grammar/src\` is the upstream's generated parser (see \`UPSTREAM\`).
#![expect(unsafe_code, reason = "the generated parser is C: this is its one entry point, which tree-sitter documents as safe to call")]

use tree_sitter_language::LanguageFn;

unsafe extern "C" {
    fn tree_sitter_$name() -> *const ();
}

/// The language of $name.
// SAFETY: the function is the generated parser's entry point, which takes nothing and returns a pointer to a static language.
pub const LANGUAGE: LanguageFn = unsafe { LanguageFn::from_raw(tree_sitter_$name) };
RUST
fi
echo "vendored $name at $(git -C "$scratch" rev-parse --short "$commit") into $crate"
