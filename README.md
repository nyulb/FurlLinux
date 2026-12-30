# Furl

**Small archives in seconds.** Furl packs files about as small as 7-Zip at its strongest, or smaller, in a small part of the time. For Windows and Linux it is an app, an entry in the right-click menu and a command line tool.
It opens ZIP, 7z, RAR, TAR and many other archives as well.

**[Download Furl](https://github.com/rockenrooster/Furl/releases/latest)**: `Furl-Setup.exe` installs it, the ZIP file works without installing. For Linux there are packages with the command line tool for x86-64 and ARM64, and `./install-linux.sh` builds the app from the sources and installs it.

![An archive in Furl](docs/images/archive.png)

## How small, how fast?

<!-- evidence: graph-overview -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/overview-dark.svg">
  <img alt="What becomes of 1 GB. Furl Fast: size 257 MB, time to pack 1.55 s, time to unpack 1.52 s; Furl Balanced: size 220 MB, time to pack 3.37 s, time to unpack 2.61 s; Furl Maximum: size 197 MB, time to pack 9.42 s, time to unpack 3.65 s; Furl Ultra: size 172 MB, time to pack 14.4 s, time to unpack 10.5 s; zstd: size 326 MB, time to pack 2.44 s, time to unpack 3.11 s; 7-Zip: size 244 MB, time to pack 103 s, time to unpack 10.6 s; 7-Zip Ultra: size 235 MB, time to pack 145 s, time to unpack 11.6 s" src="docs/images/overview-light.svg">
</picture>
<!-- end -->

<!-- evidence: levels -->
- **Balanced**, the default: 7 % smaller than 7-Zip at its strongest, packed 43 times as quickly and unpacked 4 times as quickly.
- **Maximum:** 16 % smaller than 7-Zip at its strongest, packed 15 times as quickly.
- **Fast:** 21 % smaller than zstd, and quicker both ways.
- **Ultra,** if you switch it on: 27 % smaller than 7-Zip at its strongest. It takes longer, to unpack as well.
<!-- end -->

**It depends on your files:**

<!-- evidence: graph-kinds -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/kinds-dark.svg">
  <img alt="Smaller or larger than 7-Zip Ultra? Packages, packed files: Balanced −18 %; Office files, PDF, mail: Balanced −11 %; Sound: Balanced −10 %; Photographs and pictures: Balanced −7 %; Other text (JSON, XML, logs): Balanced −6 %; Databases, science, maps: Balanced −6 %; Games and 3D: Balanced −6 %; Source code: Balanced −4 %; Windows and Linux programs: Balanced +1 %; Fonts and translations: Balanced +4 %; Video: Balanced +6 %; Programs for ARM, Java, web: Balanced +7 %" src="docs/images/kinds-light.svg">
</picture>
<!-- end -->

[All results](docs/BENCHMARKS.md), good and bad, and how you can measure it yourself.

## What speaks against it

- **Only Furl opens `.furl` files,** and it is young: version 1.0 is from December 2026. Keep the originals of what you cannot lose. For people without Furl, make a ZIP file, or an archive that unpacks itself.
- **It takes more memory than zstd:** some hundred megabytes, and a few gigabytes for very large folders.
- **It needs many cores to be quick.** On a small PC with one or two of them, zstd is far quicker.

## What else it can do

- **Keep versions of a folder,** like a backup. Only what has changed takes time and room, and every version can be opened again.
- **Pack once more what is packed already:** packages, documents, pictures. When you unpack them they are the very same files.
- **Make archives that unpack themselves,** for people who do not have Furl.
- **Lock an archive with a password** (AES-256), names of files included.
- **Save what can be saved** from a damaged archive.

| | | |
|---|---|---|
| ![A new archive](docs/images/create.png) | ![The versions in an archive](docs/images/versions.png) | ![Unfurling](docs/images/unfurling.png) |

[Using Furl](docs/GUIDE.md) shows all of it.

## On the command line

```
furl a photos.furl D:\Photos         pack
furl x photos.furl -o D:\Restored    unpack
furl l photos.furl                   list
furl t photos.furl                   test
furl s work.furl D:\Work             keep another version of a folder
```

`-1`, `-2`, `-3` and `-4` are the levels, `-p` sets a password, and `furl` alone lists the rest.

## What it needs

Windows 10 or 11, or Linux, and a processor from about the last ten years (with AVX2: Intel since 2013, AMD since 2015). On Linux ARM64 will do as well.

## Read on

- [Using Furl](docs/GUIDE.md): the app, the menu, versions, other kinds of archives, limits
- [How Furl works](docs/HOW-IT-WORKS.md), in plain words
- [Benchmarks](docs/BENCHMARKS.md) · [Is it safe?](docs/SAFETY.md) · [What is new](CHANGELOG.md) · [What comes next](docs/ROADMAP.md)
- For developers: [working on Furl](docs/DEVELOPMENT.md) · [the format](docs/FORMAT.md) · [contributing](CONTRIBUTING.md)

Does Furl pack some files badly, or get something wrong? [Tell us](https://github.com/rockenrooster/Furl/issues), such cases help most.

Furl is free, under the [MIT License](LICENSE). [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md) lists what others have contributed.
