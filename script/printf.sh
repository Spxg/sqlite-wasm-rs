#!/bin/sh
set -eu

tag=v4.2.2
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

curl -fsSL "https://github.com/mpaland/printf/archive/refs/tags/$tag.tar.gz" -o "$tmp/printf.tar.gz"
tar -xzf "$tmp/printf.tar.gz" -C "$tmp" --strip-components=1 \
    "printf-${tag#v}/printf.c" "printf-${tag#v}/printf.h"
for file in printf.c printf.h; do
    sed 's/[[:blank:]]*$//' "$tmp/$file" > "shim/printf/$file"
done
