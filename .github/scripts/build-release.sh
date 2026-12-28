#!/bin/bash
# Builds the release archive into target/dist, with the libraries of build-deps.sh linked in.
#
#   build-release.sh VERSION
#
# VYOO_DEPS is the prefix they were built in.
set -euo pipefail

version=${1:?usage: build-release.sh VERSION}
deps=${VYOO_DEPS:?set VYOO_DEPS to the prefix of build-deps.sh}

export PKG_CONFIG_PATH="$deps/lib/pkgconfig"
for lib in AVFORMAT AVCODEC AVUTIL AVFILTER SWSCALE SWRESAMPLE ASS PLACEBO; do
    export "LIB${lib}_STATIC=1"
done
CARGO_PROFILE_RELEASE_STRIP=true cargo build --release --locked

# What the archive says it needs from the system, and nothing else.
allowed='ld-linux-.*|lib(c|m|gcc_s|stdc\+\+|z|vulkan|va|va-drm|drm|asound|fontconfig|xkbcommon)'
needed=$(objdump -p target/release/vyoo | awk '$1 == "NEEDED" { print $2 }')
if grep -vE "^($allowed)\.so(\.[0-9]+)*$" <<<"$needed"; then
    echo "the binary needs the libraries above, which are not among those it may" >&2
    exit 1
fi

name=vyoo-v$version-linux-$(uname -m)
rm -rf target/dist
mkdir -p "target/dist/$name"
cp target/release/vyoo README.md LICENSE-MIT LICENSE-APACHE .github/THIRD-PARTY.md \
    dev.valonso.Vyoo.desktop assets/icons/dev.valonso.Vyoo.svg "target/dist/$name/"
tar -C target/dist --owner=0 --group=0 -czf "target/dist/$name.tar.gz" "$name"
rm -r "target/dist/$name"
(cd target/dist && sha256sum "$name.tar.gz" >"$name.tar.gz.sha256")
