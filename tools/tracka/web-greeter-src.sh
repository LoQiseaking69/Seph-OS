#!/usr/bin/env bash
# Prepare a web-greeter 3.5.3 source tree (GPL-3.0) for building inside the Track A chroot.
# The bundled TypeScript themes are compiled here on the build host so the chroot needs no
# Node toolchain. Usage: web-greeter-src.sh OUTDIR
set -euo pipefail
out="${1:?usage: web-greeter-src.sh OUTDIR}"
TAG=3.5.3; THEMES_COMMIT=44283ca
# the 3.5.3 themes need TypeScript 4.x (5.x rejects their tsconfig)
TSC="${TSC:-npx -y -p typescript@4.9.5 tsc}"
rm -rf "$out"
git clone -q --depth 1 --branch "$TAG" https://github.com/JezerM/web-greeter.git "$out"
git clone -q https://github.com/JezerM/web-greeter-themes.git "$out/themes.tmp"
git -C "$out/themes.tmp" checkout -q "$THEMES_COMMIT"
git -C "$out/themes.tmp" submodule -q update --init
rm -rf "$out/themes" && mv "$out/themes.tmp" "$out/themes"
for t in gruvbox dracula; do $TSC --build "$out/themes/themes/$t"; done
# make the compiled js newer than the ts sources so make never calls tsc
find "$out/themes/themes" -path '*/js*' -exec touch {} +
echo "web-greeter $TAG source ready in $out"
