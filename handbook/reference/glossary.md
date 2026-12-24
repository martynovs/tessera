<!-- vale Tessera.Glossary = NO -->
# Glossary

Tessera's vocabulary, grouped by what the terms describe.

## Reading an entry

Each entry gives a term in bold, a short definition, and a link for details. An optional _Avoid_ line lists terms that `just handbook` flags
elsewhere in the book.

## Requirements and review

[Checking a change](../using.md) shows how these fit together.

**Rulebook**
: The YAML files that say what Tessera reads and checks. See [The rulebook](../rulebook.md).

**Requirement**
: A named selection of text from a document. Facts refer to it by its id. See [Requirements](../yaml-structure.md#requirements).

**Fact**
: An entry grounded in a requirement, Markdown source text, or both. It can supply statements for consistency checks and point to supporting
  evidence. See [Facts](../yaml-structure.md#facts).

**Evidence**
: Code, tests, or models cited in support of a fact. See [Checking a change](../using.md).

## Consistency checks

[YAML structure](../yaml-structure.md) describes the checks and the entries they read.

**Constraint**
: A condition that selected entities or their relationships must satisfy. See [Constraints](../yaml-structure.md#constraints).

**Mutant**
: A deliberate edit made in memory to see whether a check detects it. See [Mutants](../yaml-structure.md#mutants).

  _Avoid_: monkey testing.
