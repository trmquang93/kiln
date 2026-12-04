#!/usr/bin/env bash
# Copies the files `rustcanvas new`, `plugin new` and `plugin add` need out of the repository into embedded/, the tree the
# crate bakes into the binary (a published crate cannot reference ../../). Run it after changing skills/, hosts/ or
# examples/counter, and commit the result: the test `embedded_matches_the_repository` fails while the copy is stale.
#   tools/rustcanvas-cli/vendor.sh
# The list below is the single place that decides what is embedded; tests/embedded.rs walks the same list.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../.." && pwd)"
out="$here/embedded"
# build output and editor/OS litter never ship (tests/embedded.rs skips the same names)
excl=(--exclude .build --exclude build --exclude .gradle --exclude .idea --exclude xcuserdata --exclude .DS_Store --exclude local.properties)
rm -rf "$out"
mkdir -p "$out/rustcanvas" "$out/examples/counter"
rsync -a "${excl[@]}" "$repo/skills/" "$out/skills/"
rsync -a "${excl[@]}" "$repo/hosts/" "$out/hosts/"
for d in src tests assets; do rsync -a "${excl[@]}" "$repo/examples/counter/$d/" "$out/examples/counter/$d/"; done
cp "$repo/rustcanvas/Cargo.toml" "$out/rustcanvas/Cargo.toml"
# cargo leaves out every directory that holds a Cargo.toml (it is a nested package), so the package would lose those files:
# store them as Cargo.toml.embed; build.rs gives them their name back
find "$out" -name Cargo.toml -exec sh -c 'mv "$1" "$1.embed"' _ {} \;
echo "embedded/: $(find "$out" -type f | wc -l | tr -d ' ') files, $(du -sk "$out" | cut -f1) KiB"
