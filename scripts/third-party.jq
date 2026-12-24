# The registry crates of `cargo about generate --format json`, as Markdown: the licences in use, then each licence text with the crates under it.
# The workspace's own crates have no source, and the vendored grammars are told in their own section.
def sorted: sort_by(.crate.name);
def link: "- [\(.crate.name) \(.crate.version)](\(.crate.repository // "https://crates.io/crates/\(.crate.name)"))";

[.licenses[]
  | .used_by |= (map(select(.crate.source != null)) | sorted)
  | select(.used_by | length > 0)]
| sort_by([.name, .used_by[0].crate.name]) as $groups
| "### Licences in use\n",
  ($groups | group_by(.name) | map("- \(.[0].name): \(map(.used_by | length) | add) crates") | .[]),
  "",
  ($groups[] | "### \(.name)\n\nUsed by:\n\n\(.used_by | map(link) | join("\n"))\n\n```text\n\(.text | rtrimstr("\n"))\n```\n")
