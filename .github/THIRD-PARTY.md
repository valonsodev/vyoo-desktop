# Libraries in the release binary

The `vyoo` binary in a release has these libraries linked in. `.github/scripts/build-deps.sh` in
the [source](https://github.com/valonsodev/vyoo-desktop) of the same version has their exact
versions and options, and builds them again, also with changes of your own.

| Library | License |
| --- | --- |
| [FFmpeg](https://ffmpeg.org) | LGPL-3.0-or-later |
| [libplacebo](https://github.com/haasn/libplacebo) | LGPL-2.1-or-later |
| [FriBidi](https://github.com/fribidi/fribidi) | LGPL-2.1-or-later |
| [libass](https://github.com/libass/libass) | ISC |
| [HarfBuzz](https://github.com/harfbuzz/harfbuzz) | MIT |
| [FreeType](https://freetype.org) | FreeType License |
| [dav1d](https://code.videolan.org/videolan/dav1d) | BSD-2-Clause |
| [zimg](https://github.com/sekrit-twc/zimg) | WTFPL |
| [glslang](https://github.com/KhronosGroup/glslang) | BSD-3-Clause and others |
| [OpenSSL](https://openssl.org) | Apache-2.0 |

The Rust libraries are listed in `Cargo.lock`.
