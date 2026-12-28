<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/logo-dark.svg">
    <img src="docs/logo-light.svg" alt="Vyoo" height="90">
  </picture>
</p>

Vyoo is a native Linux client for [Kyoo](https://github.com/zoriya/kyoo), the self-hosted media server.
Browse your library and play it with hardware decoding, without a webview or an external player.
Built in Rust with [zgui](https://github.com/zortax/zgui) and
[videox](https://github.com/valonsodev/videox).

There is also [Vyoo for Android and Android TV](https://github.com/valonsodev/vyoo-mobile).

![Home](docs/home.webp)

| | |
| --- | --- |
| ![Library](docs/library.webp) | ![Series page](docs/show.webp) |

![Player](docs/player.webp)

## Install

Download `vyoo-…-linux-x86_64.tar.gz` from the
[latest release](https://github.com/valonsodev/vyoo-desktop/releases/latest), unpack it and run
`./vyoo`. FFmpeg, libplacebo and libass are built in. It needs glibc 2.35 or later (Ubuntu 22.04,
Debian 12, Fedora 36), a Vulkan driver, and the VA-API, ALSA and fontconfig libraries that desktops
come with.

To have it in your applications menu:

```sh
install -Dm755 vyoo ~/.local/bin/vyoo
install -Dm644 dev.valonso.Vyoo.desktop -t ~/.local/share/applications
install -Dm644 dev.valonso.Vyoo.svg -t ~/.local/share/icons/hicolor/scalable/apps
```

## Build

You need stable Rust, a C compiler, `pkg-config`, FFmpeg, libass, libplacebo, ALSA, xkbcommon and the Vulkan
headers and loader. On Arch Linux:

```sh
sudo pacman -S --needed base-devel git rust ffmpeg libplacebo libass alsa-lib \
    vulkan-headers vulkan-icd-loader fontconfig libxkbcommon
```

Then:

```sh
git clone https://github.com/valonsodev/vyoo-desktop
cd vyoo-desktop
cargo run --release
```

## License

[MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), at your option. The bundled Barlow fonts use the
[OFL](assets/fonts/OFL.txt). The screenshots show [Blender Studio](https://studio.blender.org/films/)
films, licensed [CC BY](https://creativecommons.org/licenses/by/4.0/).
