# YAML structure

A rulebook is a directory of YAML files. Tessera loads them all before processing any rule. File names do not affect what an entry means;
for example, a requirement and its facts can be in one file or in separate files. The [walkthrough](using.md) uses Tessera's own rulebook.

- [Files and selectors](#files-and-selectors)
- [`requirements:`](#requirements)
- [`facts:`](#facts)
- [`rules:`](#rules)
- [`checks:`](#checks)
- [`entities:`](#entities)
- [`links:`](#links)
- [`constraints:`](#constraints)
- [`mutants:`](#mutants)

## Files and selectors

`file` names one project-relative path. `files` takes one path or a list. A discovery selector can use globs in `files`; comparisons in
`checks:` name each file explicitly so the list can be reviewed in the YAML.

- `query` selects text with a tree-sitter query. Capture the node whose text is needed. A list of queries on a source requires each query to
  match. `inline: true` reads Markdown inline nodes, such as code spans.
- `item` is shorthand for a named declaration or Markdown heading, where the language has named items. For example,
  `{file: crates/cli/src/commands/project_check.rs, item: check_project}` selects that Rust function. TOML and `justfile` need a query or regex.
- `take` keeps the part matched by a regex. With a query it runs over the selected text. In a comparison, `in: capture` names the capture on
  which to run it. On its own, `take` can select text directly from a file.
- `give` builds a value from the named captures. Without it, a place keeps the whole selected text, or the whole regex match if `take` is
  present. For example, `take: 'max_width = (?<width>[0-9]+)'` with `give: "$width"` keeps `160` from Tessera's `rustfmt.toml`.

Use `tessera tree <file>` to see which nodes a query can capture.

## `requirements:`

Each named requirement has a unique `id` assigned in YAML and a selector for its text. Facts refer to that id, not the Markdown heading
or file name. Tessera checks the final text for changes and saves it verbatim in `review.lock` when accepted.

```yaml
requirements:
  - id: line-width
    file: AGENTS.md
    query: '((list_item) @item (#match? @item "Lines are at most"))'
```

This is the line-width requirement from [Checking a change](using.md). `tessera requirements line-width` lists the actual selected text and
its fact count. Each requirement needs at least one fact. When fewer facts name a requirement than at acceptance, `check` reports the drop.
A rise is not a finding; accepting the requirement updates its count.

A discovery entry has `files` and a `query` but no `id`. It reports each selected block not picked by a named requirement:

```yaml
requirements:
  - files: AGENTS.md
    query: '((list_item) @item (#match? @item "Lines are at most"))'
```

### `except`

An exception on a discovery entry removes whole blocks. On a named requirement it removes selected text before review. An exception uses
`query` or `take`, and requires a `reason`. It must name its `file` unless the parent entry names one literal path. A glob that happens to
match one file does not count as a literal path.

This discovery example is exercised in the repository's `project_review` CLI tests. The explanatory block is ignored and the answer block
is reported as `unlisted`:

```yaml
requirements:
  - files: spec.md
    query: '((section) @req (#match? @req "^## Requirement: "))'
    except:
      - take: No requirement here
        reason: Example text
```

The same tests use this named requirement to exclude nested scenario sections. Listing `answer` preserves its heading and paragraph, not the
scenario:

```yaml
requirements:
  - id: answer
    file: spec.md
    query: '((section) @req (#match? @req "^## Requirement: Answer"))'
    except:
      - query: '((section) @scenario (#match? @scenario "^### Scenario: "))'
        reason: The answer scenario is not part of this statement.
```

## `facts:`

A `name` identifies the fact in findings and in the lock. A fact uses `requirement`, `source`, or both. `requirement` names an id;
`source` reads Markdown directly. Sources each get their own selector. `evidence` points to the supporting code, tests, or models without
requiring the code to use the document's words. A fact that names a requirement must have evidence.

A fact without `statements:` still tracks its inputs for review. [Checking a change](using.md) shows the line-width example. For a fact
that contributes statements, this is the no-rewrite policy from `rulebook/rules.yaml`:

```yaml
facts:
  - name: Acceptance does not rewrite YAML or project files
    source:
      - file: README.md
        query: '((paragraph (inline) @p) (#match? @p "rewrite the YAML or the project files"))'
    statements:
      - "`Tessera` must not `rewrite` `YAML`"
      - "`Tessera` must not `rewrite` `project files`"
```

`statements` takes one quoted statement or a list. A statement has an actor, `must` or `must not`, an action, and optionally an object.
The actor and object are entities; the backticks separate terms. The terms of each statement must occur across the requirement text and
all selected source text together. Evidence does not supply terms.

A statement `` `A` is `B` `` says every A is a B. Tessera follows chains of these relationships and applies obligations to members of the
actor and object classes. It reports both facts when one requires an action and the other forbids the same action for an actor and object
that overlap. The `project_review` tests check this with a fee account that is a special account, which in turn is an Account: requiring a
deposit into accounts conflicts with forbidding a deposit into fee accounts.

## `rules:`

`for` is one statement pattern or a list; every matching statement is checked. A rule has exactly one of `require` or `forbid`. A `$` variable
in a backticked term binds to the matching entity or action. The same variable retains its value across the two patterns. Tessera names the
statement and its fact when the comparison fails.

This is the rule in `rulebook/rules.yaml`. If the YAML statement remains but the project-files statement is removed, it reports the fact:

```yaml
rules:
  - name: The no-rewrite policy covers YAML and project files
    for: "`$tool` must not `rewrite` `YAML`"
    require: "`$tool` must not `rewrite` `project files`"
```

## `checks:`

Checks compare values from files and never need acceptance. `within` requires every value from the first side to exist on the second.
`same` requires both sides to read the same values. `count` compares a stated number on the first side with the number of distinct values
on the second. A finding uses the check's `name`. For example, the number of checks stated in `README.md` is verified by:

```yaml
checks:
  - name: the README says how many checks this rulebook has
    count:
      - files: README.md
        take: 'repository has (?<number>\w+) checks'
        give: "$number"
      - files: rulebook/checks.yaml
        take: '(?m)^  - name: (?<name>.+)$'
        give: "$name"
```

The CLI flag comparison also uses `inline` to find Markdown code spans, `in` to run a regex inside them, and `dashes` to convert underscores
to hyphens. `block` splits text and `has` keeps only matching blocks. `give: "${variant:snake}"` maps a captured `MarketMaker` to `market_maker`.

## `entities:`

`entity` names the class, `files` and `query` say what to read, `give` gives each entity its key, and `set` supplies named properties.
Entries with the same class and key describe the same entity. In `rulebook/recipes.yaml`, one entry defines recipes and a second adds
`described` to those with a comment:

```yaml
entities:
  - entity: Recipe
    files: justfile
    query: '(recipe_header name: (identifier) @recipe)'
    give: "$recipe"
    set: {name: "$recipe"}
  - entity: Recipe
    files: justfile
    query: '((comment) @comment . (recipe (recipe_header name: (identifier) @recipe)))'
    give: "$recipe"
    set: {described: "$comment"}
```

## `links:`

A link reads relationships from files. Both `Class:key` endpoints must already exist in `entities:`. Linking a target never defines it.
The recipe link from `rulebook/recipes.yaml` reads relationships such as `coverage` depending on `crap`:

```yaml
links:
  - files: justfile
    query: >-
      (recipe_header name: (identifier) @recipe
        (dependencies (dependency name: (identifier) @dependency)))
    statements: "`Recipe:$recipe` `depends on` `Recipe:$dependency`"
```

For several files, use `source:` like a fact. Each selector supplies captures; if two sources capture the same name they must agree. The
`project_review` tests use the README's `just notices` example and the `notices` definition in the `justfile`:

```yaml
links:
  - source:
      - file: README.md
        take: 'Generated by `just (?<recipe>[a-z-]+)`'
      - file: justfile
        query: '((recipe_header name: (identifier) @recipe) (#eq? @recipe "notices"))'
    statements: "`Document:README` `mentions` `Recipe:$recipe`"
```

## `constraints:`

`name` identifies the constraint. `entities` takes one class or a list, and every entity of each class is checked. `props` takes one property
or a list; every listed property is required. Tessera reports one finding per entity missing any of them. `must` adds further conditions;
`acyclic` follows links with the named action and reports each entity that can reach itself.

```yaml
constraints:
  - name: RecipeIsDescribed
    entities: Recipe
    props: described
  - name: RecipeDependenciesAreAcyclic
    entities: Recipe
    must:
      - acyclic: "depends on"
        message: depends on itself through one or more recipes
```

## `mutants:`

`file` names a project file. `find` is literal text, and `replace` replaces its first match in memory. `checks` takes one name or a list;
every named check must produce a new finding. No project file is written. `tessera mutants` runs these separately from `tessera check`.

```yaml
mutants:
  - checks: RecipeIsDescribed
    file: justfile
    find: "# List available recipes.\ndefault:"
    replace: "default:"
```

The full `rulebook/recipes.yaml` also tests the cycle constraint by changing `coverage` to depend on `gate`, which already depends on `coverage`.
Both mutants were caught on a committed copy of Tessera's own `justfile`.
