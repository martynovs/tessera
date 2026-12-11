# Introduction

Tessera checks whether a project's requirements, documents, and code still agree. A rulebook is a set of YAML files in the project that says what to
compare, what evidence supports each requirement, and what should be reviewed again when it changes.

For example, Tessera's own rulebook checks every `just` recipe named in `README.md` or `AGENTS.md` against the `justfile`. If the README mentions
`just ghost` and no such recipe exists, the check reports the reference in the README. No review is needed to tell whether a recipe exists.

A requirement backed by code, tests, or models needs a different kind of check. Tessera can report that the cited text or code changed since it was
accepted. That is a prompt to review the evidence, not proof that the implementation is wrong. The rulebook can also express relationships between
requirements so that stated obligations which conflict can be reported together.

[Checking a change](using.md) walks through an accepted requirement and an evidence diff. [YAML structure](yaml-structure.md) and
[Command line](cli.md) are the reference. [The rulebook](rulebook.md) describes compatibility syntax.
