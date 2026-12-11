# List available recipes.
default:
    @just --list

# Per-function line-coverage floor (percent), and the CRAP threshold.
cov_floor := "90"
crap_threshold := "29"
crap_excludes := "--exclude 'tmp/**' --exclude '**/tests/**' --exclude '**/build.rs' --exclude 'crates/grammar-*/**'"

# Run the tools: `just run --help`, `just run graph --project <repository> --rulebook <directory>`.
run *args:
    @cargo run --quiet -p tessera -- {{ args }}

# Tests are nextest's, never `cargo test`; `-E` narrows them.
test *args:
    cargo nextest run --workspace {{ args }}

# Lint the workspace (pedantic and strict), warnings denied.
clippy:
    cargo clippy --workspace --all-targets -- -D warnings

# Format all code.
fmt:
    cargo fmt --all

# Check formatting, changing nothing.
fmt-check:
    cargo fmt --all --check && echo "every file is formatted"

# Lines of at most 160 columns in what the formatter cannot wrap (comments, strings); the vendored parsers are not ours.
[script("bash")]
lint:
    set -euo pipefail
    if rg -n --glob '*.rs' --glob '!crates/grammar-*/**' '.{161,}' crates; then echo "lines of more than 160 columns" >&2; exit 1; fi
    echo "no line over 160 columns"

# Run every test, once, with coverage (the data `coverage` reads), and fail on a function over the CRAP threshold.
[script("bash")]
crap:
    set -euo pipefail
    mkdir -p tmp
    cargo llvm-cov nextest --workspace --no-cfg-coverage --lcov --output-path tmp/lcov.info
    cargo crap --lcov tmp/lcov.info {{ crap_excludes }} --format json --output tmp/crap-now.json >/dev/null
    cargo crap --lcov tmp/lcov.info {{ crap_excludes }} --threshold {{ crap_threshold }} --fail-above

# Check the per-function coverage floor on the data of `crap` (cargo-crap reports percentages, not fractions).
[script("bash")]
coverage: crap
    set -euo pipefail
    under=$(jq --argjson f {{ cov_floor }} '[.entries[] | select(.coverage < $f)] | length' tmp/crap-now.json)
    if [ "$under" -gt 0 ]; then
        echo "Coverage floor FAILED: $under function(s) below {{ cov_floor }}%"
        jq --argjson f {{ cov_floor }} -r '.entries[] | select(.coverage < $f) | "  \(.coverage)%  \(.function)  [\(.file):\(.line)]"' tmp/crap-now.json
        exit 1
    fi
    echo "Coverage floor PASSED: every function at {{ cov_floor }}% or more"

# Fail naming each hand-written .rs file over 30 KB: compact its comments before splitting the code.
[script("bash")]
large-files:
    set -euo pipefail
    found=$(find crates -type f -name '*.rs' -not -path '*/target/*' -size +30k || true)
    if [ -z "$found" ]; then echo "(no source files over 30k)"; else echo "$found"; exit 1; fi

# Unused dependencies, and the dependency policy of .cargo/deny.toml (licences, bans, sources, advisories).
deps:
    cargo machete crates
    cargo deny --config .cargo/deny.toml check

# Write NOTICE and THIRD-PARTY-NOTICES.md: the vendored grammars and the crates linked in, with their licences.
notices:
    scripts/notices.sh .

# Fail when NOTICE or THIRD-PARTY-NOTICES.md is not what `just notices` writes now (a dependency or a vendored grammar changed).
[script("bash")]
notices-check:
    set -euo pipefail
    scripts/notices.sh tmp/notices
    diff -q NOTICE tmp/notices/NOTICE && diff -q THIRD-PARTY-NOTICES.md tmp/notices/THIRD-PARTY-NOTICES.md
    echo "the notices are current"

# Build the handbook with its preprocessors, check its prose and verify the rendered links.
handbook:
    bash scripts/handbook.sh

# Everything a change owes before review. `crap` runs the tests, once, so there is no `test` step of its own.
gate: fmt-check clippy lint large-files deps notices-check crap coverage handbook

# Vendor (or refresh) a grammar as the crate grammar-<name>: `just vendor-grammar quint <repository> <commit> Apache-2.0`.
vendor-grammar name repository commit licence subdirectory=".":
    scripts/vendor-grammar.sh {{ name }} {{ repository }} {{ commit }} {{ licence }} {{ subdirectory }}

# Clear files from ./tmp.
tmp:
    @mkdir -p tmp
    @find tmp -maxdepth 1 -type f -delete
