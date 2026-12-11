# The rulebook

A rulebook is a directory of YAML files, in the repository of the project it judges. Every file is read the same way: a mapping whose top-level
keys say what each part is, and never the file's name. A rule can sit in any file and move to another, and a directory is all its files together.
Names must be unique across the files. `tessera schema --out schema.json` writes the JSON Schema of these files, and a file that starts with
`# yaml-language-server: $schema=schema.json` is checked by an editor against it.

| Key | What it holds |
|---|---|
| `about` | One line: what this file is for. |
| `checks` | Rules that compare what files say, or ask a person to read them together. Run by `tessera checks`. |
| `entities` | What is read into a graph. Read by `tessera graph`. |
| `shapes` | Rules over the entities of that graph. |
| `faults` | One edit for each shape, which the shape must notice. Run by `tessera graph --faults`. |
| `proofs` | Not read by Tessera: room for a project's own notes on what a test must break. |

The rulebook of this repository is [`rulebook/`](../rulebook): every example below is in it.

## A side

A side is what is read from a project: which files, which part of each, and how each value is named. Every check and every entity is made of
sides.

| Key | What it does |
|---|---|
| `files` | Globs, relative to the root of the project. `*` stays inside one directory and `**` crosses directories. A path with a part that starts with a dot is found only by a glob that names it. |
| `item` | Cut each file to the declaration of that name, or to the Markdown section under that heading. |
| `inline` | Markdown: run the query on the inline grammar (code spans, emphasis, links) instead of the block grammar. |
| `query` | A tree-sitter query. Its captures, `@name`, fill `give` as `$name`. `tessera tree <file>` prints the syntax tree to write one against. |
| `in` | With `take` and `query`: the capture whose text the regex reads. |
| `take` | A regex with named groups. Alone it reads the whole file; with `query` and `in` it reads one captured node, for the words of a sentence. |
| `from` | Prose only: a regex where the part to read starts. |
| `to` | Prose only: a regex where it ends. |
| `block` | A regex that splits the text into blocks. |
| `has` | Keep only the blocks this regex matches. |
| `give` | The value: `$name` for a capture or a group, `$NAME` upper-cased, and `$dir` and `$stem` for the directory and the stem of the file. |
| `dashes` | Read underscores as dashes, so that `my_flag` and `--my-flag` are one value. |

A rule that matches nothing is an error, never agreement. Where a rule takes a list of sides, one entry can itself be a list of sides, which are
read together as one: a query is written for one grammar, so a side that spans two grammars is two sides.

The lists of `within`, `same` and `count` compare values as a document writes them: a run of white space is one space, and a path parameter in
braces reads as `{}`. A `reviewed` side keeps the text exactly as it is written, because a person reads it.

## Checks

A check has a `name`, unique in the rulebook, and one of four kinds. The kind is the key that holds its sides.

**`within`** takes two sides: every value of the first must be in the second. The first rule of [`rulebook/checks.yaml`](../rulebook/checks.yaml)
asks that every `just` recipe the README and `AGENTS.md` name exists in the `justfile`. A value missing from the second is reported where the
first read it: `README.md:12  ghost  — no such thing`.

**`same`** takes two or more sides, which must read the same values. The second rule asks that the README names the command line flags the tool
takes and no others. A value missing on one side is reported where it was read, with the file that lacks it:
`README.md:1  --ghost  — not in crates/cli/src/main.rs`.

**`count`** takes two sides: the first states a number, in digits or as a word up to twenty, and the second is a list that has that many
different values. The check that the README says how many checks this rulebook has is one. A number that is wrong is reported with the two
numbers it found: `README.md:1  says three, there are 10`.

**`reviewed`** takes any number of sides, which a person reads together: a statement in a document, and what keeps it true. The check is open
until someone runs `tessera accept`, and open again whenever a side reads something other than it did when it was accepted. Several of the rules
of this repository are of this kind, each tying a different kind of statement to a different kind of code: a paragraph and a function, a row of
a table and a function, an item of a list and recipes of a `justfile`, a code block and a whole YAML file, a section under a heading and one
value of a TOML file, an item of a list in another document with a configuration value and a recipe, and a paragraph and a test.

## Review

`tessera accept <name>…`, or `--all` for a first baseline, records a fingerprint of the check as it was written and of what each side read, in
`review.lock` beside the rules. `tessera checks` reports a `reviewed` check as `never accepted`, as `its sides were edited after it was
accepted` when the rule itself was edited, or as `2 src/lib.rs moved since it was accepted` for each side that reads something else. `tessera
review` shows each open check: every side whole when it was never accepted, and as old and new lines for a side that moved, when the project is
in git and holds the text that was accepted. The lock is keyed by the name of the check, so moving a rule to another file keeps it accepted.

`tessera replay` runs this over the last commits, and says how often a review would have interrupted someone: which `reviewed` checks had a side
that read something else than at the commit before.

## Entities

An entity is a thing read from the project, with properties, for the shapes to judge.

| Key | What it does |
|---|---|
| `entity` | The class. |
| `from` | A side. Its `give` is the entity's key: entries that give one class and one key describe one thing, so each can add its own properties. |
| `set` | Property to value: text with `$name` in it, a flag, or a number. |
| `number` | Properties whose text is a number word, read as the number. |
| `links` | Property to `{to: class, key: text}`: an edge to another entity, which a shape can follow through any number of steps with a SPARQL path. |

[`rulebook/recipes.yaml`](../rulebook/recipes.yaml) reads the recipes of the `justfile` as entities of the class `Recipe`, in two entries: one gives
every recipe its name, and one gives the recipes that have a comment above them that comment as `described`.

## Shapes

A shape says what must hold of the entities it applies to, and reports each one that breaks it.

| Key | What it does |
|---|---|
| `shape` | The name. A violation is reported under it, and a fault names it. |
| `on` | What it applies to: `{class: Recipe}` for every entity of a class, or `{subjectsOf: property}` for every entity that has a property. |
| `must` | A list of what must hold. Each is `{has: property, message: …}`, which fails for an entity with no such property, or `{select: …, message: …}`. |

A `select` is a SPARQL SELECT of the entities that break the rule. `$this` is the focus entity, the properties the entities set are in the `rx:`
prefix, and a second selected variable is shown as the value found wrong. In [`rulebook/recipes.yaml`](../rulebook/recipes.yaml) the shape
`RecipeIsDescribed` asks that every recipe has `described`.

## Faults

A fault proves that a shape can fire. `tessera graph --faults` makes the edit in memory, reads the project again, and asks that the shape
reports something it did not before; a shape without a fault is reported as `no injected fault`.

| Key | What it does |
|---|---|
| `shape` | The shape that must notice the fault. |
| `file` | The file edited, in the project. |
| `find` | Where the edit is, exactly. |
| `replace` | What it becomes. |
| `none` | Instead of `file`, `find` and `replace`: why no edit of the project can inject this fault, and which test proves the shape instead. |

The fault of `RecipeIsDescribed` removes the comment above the `default` recipe.
