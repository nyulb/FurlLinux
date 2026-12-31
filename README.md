# Furl for Linux and Android

**This is a fork of [Furl](https://github.com/rockenrooster/Furl)**, an archiver that packs files about as small as 7-Zip Ultra, or smaller, while being much faster. The original has an app for Windows and a command-line tool for Windows and Linux. This fork adds what was missing:

- **Linux:** the whole app, native on Wayland. It looks and works like the one for Windows, down to the carpet that rolls up while it packs. No Wine needed.
- **Android:** an app made for phones and tablets, with the same engine. It lives in the branch [`android`](https://github.com/nyulb/FurlLinux/tree/android).

Both are based on **Furl 1.7.2**, and archives made on one system open on all the others. The engine, the format and nearly all of the documentation are the work of the original project. The ports are unofficial: please don't report their problems there.

![A .furl archive open in Furl on Linux](docs/images/linux/archive.png)

## Furl on Linux

| Start page | Packing | What changed between two versions |
|---|---|---|
| ![The start page with recent archives](docs/images/linux/home.png) | ![A carpet rolls up while files are packed](docs/images/linux/furling.png) | ![A list of new, changed, moved and deleted files](docs/images/linux/changes.png) |

- Drag and drop, a light, a dark and a high-contrast theme that follow your desktop, progress in a small window.
- Opens `.furl` files and adds **Furl** to the right-click menu of KDE's file manager, if you want that. Both can be switched on and off in the settings.
- Opens ZIP, 7z, RAR, TAR and others with `libarchive.so.13`, which most systems have.

**[Download Furl for Linux](https://github.com/nyulb/FurlLinux/releases/latest)**, in one of two forms:

**As an AppImage**, one file that needs no installing. Put `Furl-1.7.2-x86_64.AppImage` where it can stay, make it executable and start it:

```bash
chmod +x Furl-1.7.2-x86_64.AppImage
./Furl-1.7.2-x86_64.AppImage
```

In its settings you can let it open `.furl` files and add it to the right-click menu. `--install` adds it to your programs, and `--uninstall` takes all of that back; do that before you move or delete the file. A link to it with the name `furl` is the command-line tool.

**As a package** with a script that installs Furl for your user only, without administrator rights:

```bash
tar xzf furl-app-1.7.2-linux-x64.tar.gz
cd furl-app-1.7.2-linux-x64
./install-linux.sh
```

Then Furl is among your programs, `furl-app` starts it from a terminal, and `furl` is the command-line tool.

Both need a processor with AVX2 (Intel since 2013, AMD since 2015), a desktop with Wayland, glibc 2.30 or newer and `libxkbcommon`, which nearly every desktop has. It looks best with the font Noto Sans.

| Command | What it does |
|---|---|
| `./install-linux.sh --menus` | also opens `.furl` files with Furl and adds it to the right-click menu |
| `./install-linux.sh --uninstall` | removes everything but your settings |

To update, do the same with the new package or AppImage.

**Or build it yourself.** You need [Rust](https://rustup.rs), `gcc`, `pkg-config` and the development files of `libxkbcommon`. The same script then builds Furl, which takes a few minutes, and installs it:

```bash
git clone https://github.com/nyulb/FurlLinux.git
cd FurlLinux
./install-linux.sh
```

Furl for Linux was developed and tested on KDE Plasma; other desktops with Wayland should work, but have hardly been tried.

## Furl on Android

| Start page | An archive | Packing | Settings |
|---|---|---|---|
| ![The start page](docs/images/android/home.png) | ![The contents of an archive](docs/images/android/archive.png) | ![A finished archive](docs/images/android/packed.png) | ![The settings](docs/images/android/settings.png) |

- Packs, unpacks, searches, tests and changes `.furl` archives, with passwords and versions. Other formats, such as ZIP, don't work there yet.
- Works on in the background with a notification, takes files from **Share**, and shows pictures without unpacking them.
- For Android 9 or later, in English and Hungarian.

**[Download the APK](https://github.com/nyulb/FurlLinux/releases/tag/v1.7.2-android-1)** and open it on the phone; Android asks whether you want to allow installing from there. It is for phones and tablets with a 64-bit ARM processor, that is nearly all.

**To build it yourself** you need the Android SDK and NDK, Gradle and Rust with the target `aarch64-linux-android`:

```bash
git clone -b android https://github.com/nyulb/FurlLinux.git
cd FurlLinux/android
ANDROID_HOME=~/Android/Sdk gradle :app:assembleRelease
```

The package is then `android/app/build/outputs/apk/release/app-release.apk`. The [development guide](https://github.com/nyulb/FurlLinux/blob/android/docs/DEVELOPMENT.md#android) says how the app is put together.

## Furl on Windows

Get it from the [original project](https://github.com/rockenrooster/Furl/releases/latest).

---

*From here on this is the README of the original project, slightly adapted.*

## How does Furl compare with 7-Zip and zstd?

<!-- evidence: graph-overview -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/overview-dark.svg">
  <img alt="Archive size and time per 1 GB. Furl Fast: size 257 MB, time to pack 1.52 s, time to unpack 1.49 s; Furl Balanced: size 218 MB, time to pack 3.39 s, time to unpack 2.56 s; Furl Maximum: size 197 MB, time to pack 9.34 s, time to unpack 3.63 s; Furl Ultra: size 171 MB, time to pack 19.3 s, time to unpack 9.55 s; zstd: size 326 MB, time to pack 2.30 s, time to unpack 3.06 s; 7-Zip: size 244 MB, time to pack 103 s, time to unpack 10.6 s; 7-Zip Ultra: size 235 MB, time to pack 145 s, time to unpack 11.6 s" src="docs/images/overview-light.svg">
</picture>
<!-- end -->

<!-- evidence: levels -->
In our tests across 14 public datasets, **Balanced**, the default setting, produced archives 7% smaller than 7-Zip Ultra on average. Furl compressed the files 43x as fast and extracted them 5x as fast.

- **Fast** compressed and extracted files faster than zstd and produced archives 21% smaller than zstd.
- **Maximum** produced archives 16% smaller than 7-Zip Ultra and compressed files 16x as fast.
- **Ultra** produced the smallest archives, 27% smaller than 7-Zip Ultra. Compression and extraction both took longer than with Maximum. Ultra is experimental and off by default.
<!-- end -->

The results depend on the files and the CPU. We ran these tests on a 12-core PC.

<!-- evidence: graph-kinds -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/kinds-dark.svg">
  <img alt="Smaller or larger than 7-Zip Ultra? Packages, packed files: Balanced −22%; Sound: Balanced −13%; Office files, PDF, mail: Balanced −13%; Databases, science, maps: Balanced −10%; Games and 3D: Balanced −9%; Windows and Linux programs: Balanced −8%; Photographs and pictures: Balanced −7%; Other text (JSON, XML, logs): Balanced −7%; Source code: Balanced −4%; Programs for ARM, Java, web: Balanced −2%; Fonts and translations: Balanced −1%; Video: Balanced +5%" src="docs/images/kinds-light.svg">
</picture>
<!-- end -->

[See the full results, test setup and instructions for running your own benchmarks.](docs/BENCHMARKS.md)

## What can I do with Furl?

- **Browse archives.** Open ZIP, 7z, RAR, TAR and [other formats](docs/GUIDE.md#supported-formats). Search by name and extract just the files you need.
- **Save versions of a folder.** Keep multiple backups in one `.furl` archive. Each new version stores only the changes. You can browse, compare or restore any saved version.
- **Compress files that are already compressed.** Furl can shrink some software packages, documents and images while preserving the original files byte for byte.
- **Protect files with a password.** Furl uses AES-256 encryption for the contents and file names in password-protected `.furl` archives.
- **Recover files.** If an archive is damaged, Furl tries to extract the readable files and lists any it couldn't recover.

| Furl files into an archive | Browse saved versions | Unfurl files to a folder |
|---|---|---|
| ![New archive settings](docs/images/create.png) | ![Version history](docs/images/versions.png) | ![Extraction progress](docs/images/unfurling.png) |

[Read the user guide](docs/GUIDE.md)

## Before you choose a format

**Only Furl opens `.furl` archives.** To share files with someone who doesn't have Furl, create a ZIP or a [self-extracting archive for Windows](docs/GUIDE.md#self-extracting-archives).

Furl 1.0 came out in December 2026. Keep a separate copy of important files.

Furl uses more memory than zstd, typically a few hundred MB and sometimes several GB for large folders.

<!-- evidence: few-cores -->
Furl is made for PCs with many CPU cores. The fewer you have, the further zstd is ahead. With four threads, zstd compressed files 3.8x as fast as Balanced in our tests, though into larger archives.
<!-- end -->

## Command line

On Linux, write paths like `~/Photos` instead. Run `furl` without arguments to see all commands and options.

| Task | Command |
|---|---|
| Create an archive or add files | `furl a photos.furl D:\Photos` |
| Extract files | `furl x photos.furl -o D:\Restored` |
| List the contents | `furl l photos.furl` |
| Test the archive | `furl t photos.furl` |
| Save a new version of a folder | `furl s work.furl D:\Work` |

Use `-1` through `-4` to choose a compression level and `-p` to set a password.

## Requirements

- **Windows 11, or Windows 10 version 1809 or later,** on an x86-64 processor with AVX2 and BMI2. Most Intel processors since 2013 and AMD processors since 2015 have both, but some Celeron, Pentium and Atom models don't.
- **Linux** on an x86-64 processor with AVX2 and BMI2, or on an ARM64 processor with CRC32 instructions. The app needs a desktop with Wayland.

## Learn more

- [User guide](docs/GUIDE.md) · [How Furl works](docs/HOW-IT-WORKS.md) · [Benchmarks](docs/BENCHMARKS.md) · [Opening archives safely](docs/SAFETY.md)
- [Changelog](CHANGELOG.md) · [Roadmap](docs/ROADMAP.md)
- [Development guide](docs/DEVELOPMENT.md) · [File format](docs/FORMAT.md) · [Contributing](CONTRIBUTING.md)

Found a file that compresses poorly, or a bug that the original has as well? [Open an issue there](https://github.com/rockenrooster/Furl/issues) with your Furl version, the file type and what happened.

Furl is free and open source under the [MIT License](LICENSE). See [third-party notices](THIRD-PARTY-NOTICES.md) for other components and their licenses.
