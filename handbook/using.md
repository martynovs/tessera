# Checking a change

Tessera's own rulebook checks the line-width policy in `AGENTS.md`. The requirement has an id, and one fact ties it to the formatter setting and the
recipe that runs lint. This is the entry in `rulebook/facts.yaml`:

```yaml
requirements:
  - id: line-width
    file: AGENTS.md
    query: '((list_item) @item (#match? @item "Lines are at most"))'

facts:
  - name: the maximum line width the documents state is the one the formatter and the lint keep
    requirement: line-width
    evidence:
      - file: rustfmt.toml
        take: 'max_width = (?<width>[0-9]+)'
        give: "$width"
      - file: justfile
        query: '((recipe (recipe_header name: (identifier) @n)) @recipe (#eq? @n "lint"))'
        give: "$recipe"
```

Run `tessera requirements line-width` to see the selected text and its fact count. Run `tessera check` to see missing evidence, inconsistencies,
and items that haven't been accepted. After reviewing the requirement and evidence together, accept them by name:

```sh
fact='the maximum line width the documents state is the one the formatter and the lint keep'
tessera accept line-width "$fact"
```

Tessera checks committed inputs. If an input still has local changes, acceptance reports the skipped item and continues with the rest.

In a scratch checkout made from Tessera's files, `tessera check --json` printed `{"findings":[]}` after acceptance. The next commit changed the
formatter's line width to 120 and left the policy alone. `tessera review "$fact"` reported the changed `rustfmt.toml` selection without printing a
diff. `tessera diff "$fact"` read the old value from Git and printed:

```diff
--- rustfmt.toml
+++ rustfmt.toml
@@ -1 +1 @@
-160
\ No newline at end of file
+120
\ No newline at end of file
```

The diff shows only the selected number because `give` returns the captured width.

## What happens after the edit

```mermaid
flowchart TD
  baseline["Accepted policy and evidence: 160 columns"] --> edit["Commit changes rustfmt.toml to 120"]
  edit --> review["review: line-width evidence changed"]
  review --> diff["diff: show 160 from Git and 120 now"]
  diff --> decision{"Is 120 the intended policy?"}
  decision -- "No" --> restore["Restore 160 and commit"]
  restore --> check["Run check again"]
  decision -- "Yes" --> update["Update the policy and lint as needed, then commit"]
  update --> confirm["Review the changed requirement and fact"]
  confirm --> accept["Accept them and update review.lock"]
  accept --> check
```

A changed value isn’t automatically an inconsistency. Check whether it still agrees with the policy and with the lint recipe before accepting it.

`rulebook/recipes.yaml` also defines a constraint requiring every recipe to have a comment. `tessera mutants` removes `default`'s comment in memory
and verifies that `RecipeIsDescribed` reports a new finding. The normal `tessera check` never makes that edit.
