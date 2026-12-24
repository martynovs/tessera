#!/usr/bin/env bash
set -euo pipefail

mkdir -p tmp
work=$(mktemp -d "$(pwd)/tmp/handbook-check.XXXXXX")
trap 'find "$work" -depth -delete' EXIT
mkdir -p "$work/pele" "$work/book/assets" "$work/styles/Tessera"
cp -R handbook/. "$work/book/"
# Links outside the source book still work when the built book is served on its own.
awk '{ gsub(/\(\.\.\/rulebook\//, "(https://github.com/martynovs/tessera/blob/main/rulebook/");
       gsub(/\(\.\.\/rulebook\)/, "(https://github.com/martynovs/tessera/tree/main/rulebook)"); print }' \
    handbook/rulebook.md > "$work/book/rulebook.md"
cp handbook/book.toml "$work/pele/book.toml"
mdbook-pele install "$work/pele"
cp "$work/pele/"{pele.global.js,pele-init.js,pele.css} "$work/book/assets/"

# The glossary is also the source of the prose lint's forbidden terms.
awk '/^[[:space:]]*_Avoid_:[[:space:]]/ {
    sub(/^[[:space:]]*_Avoid_:[[:space:]]+/, ""); sub(/\.$/, "");
    count = split($0, terms, /,[[:space:]]*/);
    for (i = 1; i <= count; i++) print terms[i];
}' handbook/reference/glossary.md |
    jq -Rn '{extends: "existence", message: "Use the term in the glossary instead of %s.", level: "error",
        ignorecase: true, tokens: [inputs | select(length > 0)]}' > "$work/styles/Tessera/Glossary.yml"
printf '%s\n' 'StylesPath = styles' 'MinAlertLevel = error' '[*.md]' 'BasedOnStyles = Tessera' 'Vale.Repetition = YES' > "$work/.vale.ini"
vale --config="$work/.vale.ini" handbook
mdbook build "$work/book" --dest-dir "$(pwd)/tmp/handbook"
find tmp/handbook -type f -name '*.html' -print0 | xargs -0 lychee --offline --include-fragments --no-progress --root-dir "$(pwd)/tmp/handbook"
