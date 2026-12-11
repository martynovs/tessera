# Working in this repo

What Tessera is, and how to use it, is in [README.md](README.md). This file is how to work on it.

## 1. Think before coding

**Don't assume. Don't hide confusion. Surface tradeoffs.** State your assumptions; if several readings exist, present them; if something
is unclear, stop and name it. Push back when a simpler approach exists.

## 2. Simplicity first

**Minimum code that solves the problem. Nothing speculative.** No feature, abstraction or configurability that was not asked for, and no
error handling for impossible cases. If 200 lines could be 50, rewrite them.

## 3. Surgical changes

**Touch only what you must.** Match the existing style; mention unrelated dead code instead of deleting it; remove only what your change
made unused. Every changed line traces to the request.

**A comment earns its place or goes.** Keep only what the code cannot say: why, an invariant, a non-obvious contract, a hazard. A comment
that restates the code, narrates history ("previously…") or no longer matches the code misleads: delete it, or rewrite it in place.

## 4. Goal-driven execution

**Define success criteria and loop until verified.** A fix comes with a test that fails without it. Before calling anything done, find its
writer and its caller, not its symbol: a field nothing reads, or a function nothing calls, compiles and looks finished.

---

## Rust workflow

The task runner is `just` (`just --list`); tools are pinned by `mise.toml`, and the Rust toolchain by `rust-toolchain.toml` (a `rustc`
that is not rustup's ignores it).

- **Tests are nextest's** (`just test`, `-E` narrows), never `cargo test`. A test is a module of the crate's one test binary
  `tests/main.rs`, and reaches its subject through the public API.
- **Clippy runs with the pedantic and strict set and `-D warnings`** (`just clippy`). Fix a correctness flag; silence a cosmetic one on
  intentional code with `#[expect(..., reason = "...")]`, never `#[allow]`.
- **A function clears CRAP 29 and 90% line coverage** (`just crap`, `just coverage`) from `tests/`. Extract untestable I/O so the logic is
  reachable; never lower the bar to silence a failure.
- **Lines are at most 160 columns**: `rustfmt` wraps code, `just lint` fails on a comment or string it cannot wrap.
- **A hand-written `.rs` file over 30 KB fails `just large-files`**: compact its comments before splitting, and split only at a module
  boundary. `lib.rs` and every `mod.rs` are import-only.
- **`just gate`** runs what a change owes before review: format, clippy, line width, tests, file size and the dependency checks.
- **Change `Cargo.lock` only through cargo** (`cargo add`, `cargo update -p`), and keep `cargo deny` green: a duplicate or a licence is
  fixed or excepted with its reason in `.cargo/deny.toml`.
- **Vendored grammars** (`crates/grammar-*`) are generated C that is not ours: refresh one with `just vendor-grammar`, never edit it.
  Quint, TypeSpec and gitignore have no crates, so they are vendored; the other languages come from crates.
- **Third-party licences are stated, never assumed**: a vendored grammar keeps its upstream `LICENSE` and `NOTICE` (a refresh copies both) and an `UPSTREAM`
  naming the repository and commit. After a refresh or a dependency change, `just notices` rewrites `NOTICE` and `THIRD-PARTY-NOTICES.md`; the gate
  fails while they are stale.

## Conventions

- **All scratch lives in `./tmp/`** (git-ignored): logs, clones, ad-hoc output. Never `/tmp` or the repo root.
- **`tee` operation logs into `./tmp/`**: `set -o pipefail; <cmd> 2>&1 | tee ./tmp/<name>.log | tail -50`. Plain reads are not `tee`'d.
- **Never wait more than 15 minutes for a command**: give it a `timeout`, profile a slow run instead of waiting.
- **Prefer named fields to tuples** for identical or primitive types. **Test names start with their subject**, never an article.
- **Never edit the documents or the code of a project being judged**; a test builds its own project in a temporary directory. The rulebook
  is the one thing the tool writes.
- The TypeScript version these tools came from is kept in `tmp/ts/` as the reference to match until the Rust version does, and is then
  deleted. A copy of the whole repository as it was is `../onto-ts-2026-12-09.tgz`.
- **Do not allocate where it is not needed**: return `&str`, `Cow` or byte ranges instead of owned strings, push into one `String` instead of
  collecting a `Vec` to `join`, and clone nothing a borrow serves. What a caller needs built (a message, an item's text) is allocated once.
