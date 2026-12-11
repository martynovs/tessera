# Tessera

Tessera keeps what a project's documents say consistent with its code. Specs, handbook pages, decision records, models (Quint, TLA+) and
contracts (TypeSpec) are tiles of one picture, and Tessera shows where a tile no longer fits, and what changed in one without a counterpart
in another. It never changes the documents or the code it reads; the only files it writes are in the rulebook, which lives in the project's
repository.

## Install

**A release.** Download the archive for your platform from the [releases](https://github.com/martynovs/tessera/releases), unpack it and put
`tessera` on your `PATH`.

**With cargo.**

```sh
cargo install --git https://github.com/martynovs/tessera --locked tessera
```

## Quick start

A **rulebook** is a directory of YAML files that say which documents, code, tests, and models to compare. Tessera checks the committed project;
the default revision is Git HEAD. It reads the rulebook in the working tree, so you can test changes to a selector before accepting anything.

This repository's [rulebook](rulebook/) checks the documented command-line flags and recipes, and verifies the line-width policy against
`rustfmt.toml` and the lint recipe. From this checkout:

```sh
tessera requirements line-width
tessera check
tessera review
```

A missing recipe is an automatic finding: **every just recipe the documents name exists in the justfile**. A change to the selected lint
recipe instead reopens the line-width fact for review. The exit code is 1 when anything disagrees and 0 when nothing does; 2 means Tessera
could not run the check.

A reviewer runs `tessera diff line-width` to see the requirement text that changed, and `tessera accept line-width` to record the new text.
Accept the corresponding fact by its name to update its evidence baseline. The lock is `review.lock` beside the YAML. Tessera does not
rewrite the YAML or the project files.

Start with the [handbook introduction](handbook/introduction.md), or open the [YAML reference](handbook/yaml-structure.md).

## Commands

| Command | What it does |
|---|---|
| `tessera check` | Reports automatic findings and items that need review. |
| `tessera requirements [id…]` | Shows exact requirement text and how many facts support it. |
| `tessera review [id or fact…]` | Reports what changed since acceptance, without showing diffs. |
| `tessera diff <id>` | Shows the diff of a requirement or fact. |
| `tessera accept [id or fact…]`, `--all` | Records accepted requirements and facts in the lock. With neither names nor `--all`, it prints help. |
| `tessera mutants` | Verifies that each deliberate edit is caught by all the named checks. |
| `tessera replay --count 300` | Shows which past commits would have reopened reviews. |
| `tessera history run --count 50 --step 5`, `summary --file` | Runs the current YAML over past commits and summarizes findings that appeared or disappeared. |
| `tessera tree <file>` | Prints the syntax tree of a file (`--project`, `--rev`, `--inline`, `--anonymous`, `--from`, `--to`). |
| `tessera schema --out schema.json` | Writes the JSON Schema of the rulebook for an editor. |

For commands that judge a project, `--project` defaults to `.` and `--rulebook` to `rulebook`. Use `--rev` to select another commit.
Structured commands emit TOON by default or JSON with `--json`. Set `--cache <directory>` or `--no-cache` to control cached reads.
The separate `graph --faults` and `checks` commands remain available for rulebooks using those command layouts.

## History and replay

`history` tells you when an automatic finding appeared or disappeared. For example, it can find the commit where a README started naming
a recipe that did not exist. Use `--step 1` to inspect every commit in the range.

```sh
tessera history run --count 200 --step 5 --json > history.jsonl
tessera history summary --file history.jsonl
```

`replay` tells you how often a requirement or fact *would have* needed review. It is useful when writing a new selector: if an unrelated
comment change triggers it, narrow the selector; if a known behavior change does not, check what the selector is reading.

```sh
tessera replay --count 300
```

## Query language

A `query` uses tree-sitter to find parts of a file. `tessera tree <file>` shows the nodes the query can match. A `take` regex keeps
part of the text, and `give` can turn captured groups into a comparable value. For example, the flag check turns `no_cache` into `--no-cache`
before comparing it with the README.

This repository has three checks in [`rulebook/checks.yaml`](rulebook/checks.yaml): recipe references (`within`), CLI flags (`same`), and
the number of checks stated in this paragraph (`count`). [`rulebook/facts.yaml`](rulebook/facts.yaml) ties requirements and statements
to evidence. [`rulebook/recipes.yaml`](rulebook/recipes.yaml) reads recipe relationships, checks for dependency cycles, and tests the checks
with deliberate edits.

## Development

From a checkout, the toolchain and the tools are pinned by `mise.toml` and `rust-toolchain.toml`: `mise install` fetches them, and
`just run <command> …` runs the tool from source, as `tessera <command> …` would.

`just handbook` builds the mdBook and checks its prose and links. `just gate` runs it with format, clippy, line width, tests, file size,
dependency policy, coverage and notice checks. See [AGENTS.md](AGENTS.md) for how to work in the repository.

Tessera judges itself: [`rulebook/`](rulebook) checks that every `just` recipe that this README or `AGENTS.md` names exists, that the README
names every command line flag the tool takes and no other, and asks for a review when a statement it makes, or a page of the handbook, no longer
reads as it did beside the code that keeps it true. The tests run it on the repository, so the gate fails when a document drifts.

## Licence

Tessera is licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT licence](LICENSE-MIT), at your option.

## Third-party code

The binary contains code that is not ours, under its own licences. Every release archive carries these files, and so does the repository:

- [NOTICE](NOTICE): what is vendored, and where it comes from: the upstream repository, the commit, the licence and the copyright holder.
- [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md): the licence text of each vendored grammar, and of every Rust crate linked in, with the crates
  under each text. Generated by `just notices` (`cargo about`); `just gate` fails when it is out of date.

The tree-sitter grammars, vendored as `crates/grammar-*` because no crate of them is published:

| Grammar | Upstream | Licence |
|---|---|---|
| Quint | [LegacyCodeHQ/tree-sitter-quint](https://github.com/LegacyCodeHQ/tree-sitter-quint) | Apache-2.0 |
| TypeSpec | [perplexityai/treesitter-typespec](https://github.com/perplexityai/treesitter-typespec) | Apache-2.0 |
| just | [IndianBoy42/tree-sitter-just](https://github.com/IndianBoy42/tree-sitter-just) | Apache-2.0 |
| gitignore | [shunsambongi/tree-sitter-gitignore](https://github.com/shunsambongi/tree-sitter-gitignore) | MIT |
| Dockerfile | [camdencheek/tree-sitter-dockerfile](https://github.com/camdencheek/tree-sitter-dockerfile) | MIT |

Each keeps its upstream `LICENSE` (and the Quint grammar its `NOTICE`) in its crate, with an `UPSTREAM` file naming the commit it was taken
from. The other grammars, and everything else we depend on, come from crates.io.
