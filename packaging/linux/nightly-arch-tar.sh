#!/usr/bin/env bash
# Stage the SnipeTexture Nightly-only handoff for the Arch packager.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
source_tree="$1"
work="$2"
destination="$3"
basename="$4"
stage="$work/$basename"

mkdir -p "$work"
cp -R "$source_tree" "$stage"
# The Nightly package is GUI-only: snipetexture-cli would read and rewrite Stable's
# Documents/SnipeTexture brushes, which a private profile cannot redirect.
rm -f "$stage/bin/snipetexture-cli"
mkdir "$stage/bin/.snipetexture-nightly"
mv "$stage/bin/snipetexture" "$stage/bin/.snipetexture-nightly/snipetexture"
cp "$here/nightly-arch-launch.sh" "$stage/bin/snipetexture"
chmod 755 "$stage/bin/snipetexture"
tar -C "$work" -czf "$destination/$basename.tar.gz" "$basename"
echo "wrote $destination/$basename.tar.gz"
