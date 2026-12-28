#!/bin/bash
# Builds FFmpeg, libass and libplacebo as static libraries, with what they need, for a release
# binary that does not depend on the versions a distribution has. FFmpeg is built under the LGPL,
# without encoders or muxers.
#
#   build-deps.sh PREFIX
#
# The Vulkan loader, VA-API, ALSA, fontconfig and glibc come from the system instead: they have to
# match its drivers, sound server and fonts.
set -euo pipefail

prefix=$(realpath -m "${1:?usage: build-deps.sh PREFIX}")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
# For each library; several are built at once.
jobs=${JOBS:-$(nproc)}
mkdir -p "$prefix"
export PKG_CONFIG_PATH="$prefix/lib/pkgconfig:$prefix/share/pkgconfig"
export CFLAGS="-O2 -fPIC" CXXFLAGS="-O2 -fPIC"
export CMAKE_POLICY_VERSION_MINIMUM=3.5

# Unpacks a release archive into $work/NAME after checking it.
archive() { # NAME SHA256 URL
    curl -fsSL --retry 5 --retry-all-errors -o "$work/$1.archive" "$3"
    echo "$2  $work/$1.archive" | sha256sum --check --quiet
    mkdir "$work/$1"
    tar -xf "$work/$1.archive" -C "$work/$1" --strip-components=1
}

# Clones a tag with its submodules into $work/NAME after checking which commit it is.
repo() { # NAME COMMIT TAG URL
    git clone --quiet --depth 1 --recurse-submodules --shallow-submodules --branch "$3" "$4" "$work/$1" 2>/dev/null
    [ "$(git -C "$work/$1" rev-parse HEAD)" = "$2" ] || { echo "$1: $3 is not $2" >&2; return 1; }
}

# Runs a function in the background, keeping its output unless it fails.
pids=()
start() {
    echo "$1"
    ( cd "$work"; set -euo pipefail; "$1" ) >"$work/$1.log" 2>&1 &
    pids+=("$!:$1")
}
finish() {
    local job failed=0
    for job in "${pids[@]}"; do
        wait "${job%%:*}" || { failed=1; echo "--- ${job#*:} failed"; tail -n 60 "$work/${job#*:}.log"; }
    done
    pids=()
    return $failed
}

meson_install() { # NAME OPTIONS...
    local name=$1
    shift
    meson setup "$work/$name/build" "$work/$name" --prefix "$prefix" --libdir lib --buildtype release \
        --default-library static --wrap-mode nodownload "$@"
    ninja -C "$work/$name/build" -j"$jobs" install
}
cmake_install() { # NAME OPTIONS...
    local name=$1
    shift
    cmake -S "$work/$name" -B "$work/$name/build" -G Ninja -DCMAKE_BUILD_TYPE=Release \
        -DCMAKE_INSTALL_PREFIX="$prefix" -DCMAKE_INSTALL_LIBDIR=lib -DBUILD_SHARED_LIBS=OFF "$@"
    ninja -C "$work/$name/build" -j"$jobs" install
}

openssl_() {
    archive openssl 809c73022dfbda5dc7c6c6908cb838d59cbbace61c02f4e6b5cbf0b3c456ca03 \
        https://github.com/openssl/openssl/releases/download/openssl-3.5.10/openssl-3.5.10.tar.gz
    cd openssl
    # The certificates are the system's, which every distribution has here. Its configuration is for
    # its own OpenSSL and can have options that stop this one from connecting.
    ./Configure --prefix="$prefix" --libdir=lib --openssldir=/etc/ssl no-autoload-config \
        no-shared no-tests no-apps no-docs no-module
    make -j"$jobs"
    make install_dev
}
text() {
    archive freetype 93cd47eb719c325107f2d3cf087d06299e944c3b48a40b55537302304dea1dd5 \
        https://download.savannah.gnu.org/releases/freetype/freetype-2.15.0.tar.xz
    meson_install freetype -Dbrotli=disabled -Dbzip2=disabled -Dharfbuzz=disabled -Dpng=disabled -Dzlib=system
    archive harfbuzz e2ec49090744383cdbe7df808c1cedaafba06a97be8dc4211fe546ba585f12cb \
        https://github.com/harfbuzz/harfbuzz/releases/download/15.2.0/harfbuzz-15.2.0.tar.xz
    meson_install harfbuzz --auto-features disabled -Dfreetype=enabled -Dsubset=disabled \
        -Draster=disabled -Dvector=disabled -Dgpu=disabled -Dutilities=disabled -Dtests=disabled
}
fribidi() {
    archive fribidi 1de5e8073d035388b71d0b2d452b1da1f8caeea8a7702997b401fe1b6250727f \
        https://github.com/fribidi/fribidi/releases/download/v1.0.18/fribidi-1.0.18.tar.xz
    meson_install fribidi -Ddocs=false -Dbin=false -Dtests=false
}
dav1d() {
    archive dav1d bf6e056c1260cd0de03bacc41a49c738809750c7c3544ec2629070dc512562b7 \
        https://downloads.videolan.org/pub/videolan/dav1d/1.6.0/dav1d-1.6.0.tar.xz
    meson_install dav1d -Denable_tools=false -Denable_tests=false
}
zimg() {
    repo zimg f819b14e8f39d1282400b0d9543e8ef73c1b2bbd release-3.0.6 https://github.com/sekrit-twc/zimg
    cd zimg
    ./autogen.sh
    ./configure --prefix="$prefix" --disable-shared --enable-static --with-pic
    make -j"$jobs" install
}
headers() {
    repo vulkan 6802bb4733b63ed5efd3adb308a6c885ef180ea1 vulkan-sdk-1.4.363.0 https://github.com/KhronosGroup/Vulkan-Headers
    cmake_install vulkan
    repo nvcodec 0a6fba9a2820628b8103464f4c8753ee05838baa n13.1.15.0 https://github.com/FFmpeg/nv-codec-headers
    make -C nvcodec PREFIX="$prefix" install
}
glslang() {
    repo glslang e1b562a8bed273a02f30b59b66a5d499793cede5 vulkan-sdk-1.4.363.0 https://github.com/KhronosGroup/glslang
    cmake_install glslang -DENABLE_OPT=OFF -DENABLE_GLSLANG_BINARIES=OFF -DGLSLANG_TESTS=OFF
}

libass() {
    archive libass 2dca25c0e0c837ddf00b52011b3f82cac1e4ddd3ad018227806b0c2288864acc \
        https://github.com/libass/libass/releases/download/0.17.5/libass-0.17.5.tar.xz
    cd libass
    ./configure --prefix="$prefix" --disable-shared --enable-static --with-pic --disable-libunibreak
    make -j"$jobs" install
}
libplacebo() {
    repo libplacebo 275f7dea27924cdd34ab2e6c20e448b6bc4fab65 v7.387.0 https://github.com/haasn/libplacebo
    CPATH="$prefix/include" LIBRARY_PATH="$prefix/lib" meson_install libplacebo --auto-features disabled \
        -Dvulkan=enabled -Dvk-proc-addr=enabled -Dglslang=enabled -Ddovi=enabled -Ddemos=false \
        -Dvulkan-registry="$prefix/share/vulkan/registry/vk.xml"
}
ffmpeg() {
    archive ffmpeg 1a4d394ae63d190a526cd052eb4415c156b5c5e2df37efab41a7de0b8fde2433 \
        https://ffmpeg.org/releases/ffmpeg-9.1.tar.xz
    cd ffmpeg
    ./configure --prefix="$prefix" --pkg-config-flags=--static --extra-cflags="-I$prefix/include" \
        --extra-ldflags="-L$prefix/lib" --extra-libs="-lstdc++ -lm" \
        --enable-pic --disable-shared --enable-static --enable-version3 \
        --disable-programs --disable-doc --disable-debug --disable-autodetect \
        --disable-encoders --disable-muxers --disable-devices --disable-filters \
        --enable-filter=buffer,buffersink,abuffer,abuffersink,format,aformat,null,anull,scale,aresample,zscale,tonemap \
        --enable-openssl --enable-zlib --enable-libdav1d --enable-libzimg \
        --enable-vulkan --enable-vaapi --enable-libdrm --enable-ffnvcodec --enable-cuda --enable-cuvid --enable-nvdec
    make -j"$jobs"
    make install
}

for part in openssl_ text fribidi dav1d zimg headers glslang; do start $part; done
finish
for part in libass libplacebo ffmpeg; do start $part; done
finish
# Nothing may be linked from here by accident but the static libraries.
if find "$prefix" -name '*.so*' | grep .; then
    echo "shared libraries were built" >&2
    exit 1
fi
