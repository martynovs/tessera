//! Compiles the vendored parser (and its scanner, when it has one).

use std::path::Path;

fn main() {
    let src = Path::new("grammar/src");
    let mut build = cc::Build::new();
    build.std("c11").include(src).warnings(false).file(src.join("parser.c"));
    // MSVC reads the C11 these parsers are written in only with its own switches: <stdatomic.h> is still experimental there
    if build.get_compiler().is_like_msvc() {
        build.flag("/experimental:c11atomics");
        // the parser uses max_align_t, which MSVC declares only for C++, where it is a double
        build.define("max_align_t", "double");
    }
    if src.join("scanner.c").exists() {
        build.file(src.join("scanner.c"));
    }
    build.compile("tree-sitter-quint");
    println!("cargo:rerun-if-changed=grammar/src");
}
