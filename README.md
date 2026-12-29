# Furl

An archiver for Windows and Linux: a file format (`.furl`), an engine in Rust, a command line tool and an app.
ZIP, 7z, TAR, RAR and many other archives can be opened, too, and the first three made.

**[Download Furl](https://github.com/rockenrooster/Furl/releases/latest)**: `Furl-Setup.exe` installs it for everybody who uses the
PC, which takes administrator rights, and it can update itself afterwards. The ZIP file has the same programs for use without installing. For Linux there is
`furl-<version>-linux-x64.tar.gz` with the command line tool: unpack it and start `./furl`. `./install-linux.sh` builds the app from
the sources and installs it.

![An archive in Furl](docs/images/archive.png)

## How it compares

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/benchmarks-dark.svg">
  <img alt="Bars for size, time to pack and time to unpack. Source code, 101 MB: Furl Balanced 18.1 MB in 0.64 s, zstd 26.5 MB in 0.59 s, 7-Zip Ultra 20.0 MB in 22 s. One large file, 212 MB: 48.1 MB in 0.29 s, 66.2 MB in 0.26 s, 48.7 MB in 47 s. Packages, 260 MB: 220 MB in 0.51 s, 237 MB in 0.40 s, 228 MB in 24 s. A large folder, 5.9 GB: 785 MB in 12.0 s, 1,680 MB in 9.3 s, 947 MB in 230 s, and Furl Maximum 764 MB in 22 s." src="docs/images/benchmarks-light.svg" width="880">
</picture>

Furl 1.5.6, 7-Zip 26.06 and zstd 1.5.7 at their defaults, 7-Zip also at `-mx9`, on the 12 cores of a Ryzen 9 3900X. zstd needs tar for folders. Best of several runs, and everything
unpacked was compared with the original. [docs/BENCHMARKS.md](docs/BENCHMARKS.md) has all numbers as tables, the conditions, and the cases where Furl does not win.

- **Balanced** (`-2`, default) is for almost everything: smaller than 7-Zip at its strongest setting and about twenty times as quick to pack, or more. zstd needs up to a quarter less time to pack these, for archives that are 8 to 114 % larger, and more time to unpack them.
- **Maximum** (`-3`) is for archives that are kept or sent: 11 to 52 % smaller than 7-Zip at its strongest setting here, and 4 to 39 times as quick.
- **Fast** (`-1`) is for when time counts: smaller than zstd, and up to nearly four times as quick in both directions. It leaves packed files as they are.

The more cores a PC has, the better Furl does: with 16 of them Balanced was no slower than zstd nearly everywhere, with 8 it takes longer to pack ([numbers](docs/BENCHMARKS.md#the-number-of-cores)).

## How it works

Furl looks at the data before it packs it. What repeats anywhere in the archive is stored once. Text, programs, sound and photographs each have a method of their own. Files that are
packed already are opened, packed better, and later made again bit for bit. All cores of the processor work at the same time. Nothing is left out to save room; the price is memory, of
which Furl needs much more than zstd.

**[How Furl works](docs/HOW-IT-WORKS.md)** explains the engine step by step, in plain words first and in more detail for those who want it. It also says
[whether anything is lost](docs/HOW-IT-WORKS.md#is-anything-lost), [where the catch is](docs/HOW-IT-WORKS.md#where-is-the-catch), and
[how to check all of that yourself](docs/HOW-IT-WORKS.md#check-it-yourself).

## The app

| | | |
|---|---|---|
| ![Home](docs/images/home.png) | ![A new archive](docs/images/create.png) | ![Unfurling](docs/images/unfurling.png) |

`FurlApp.exe` opens, creates, updates, tests and extracts archives of all kinds. Drop files on it to furl them, or an archive
to unfurl it. Each archive is drawn as a roll whose stripes show what is inside. Light, dark and high contrast themes, a compact look
for those who want more on the screen, keyboard and screen reader support.

**While it works**, two meters show how much of the processor and of the memory Furl takes. `Pause` leaves the PC to you until you resume. `Background` goes on, but everything else on
the PC gets the processor and the disk first, so that nothing stutters. At the end you see what came of it: files, sizes, speed, and what it took.

**Right-click menu.** One entry, "Furl", opens to all commands. "Furl here" packs files and folders at once, and "Furl into an archive..." asks for
name and kind first. Archives of all kinds also have "Unfurl here" and "Unfurl to...". A job from there has a small window, which closes by itself a second after all
went well. Windows 11 shows the entry under "Show more options".

**Links.** A link in a folder can lead to something outside of it that you do not want to pass on. Before any of that gets into an archive, Furl shows you these links and what they lead
to, and asks.

| | |
|---|---|
| ![The small window of a job from the right-click menu](docs/images/small-window.png) | ![Furl asks whether to include what links lead to](docs/images/links.png) |

**Versions of a folder.** An archive can keep every state of a folder that you give it, like a backup does. Only what has changed since the last time is read and stored, so another version of
a folder with 4,500 files takes less than a second, and as much room as the changes. Any version can be looked at, tested and extracted, and forgotten again, which frees its space. If the PC goes
off in the middle of it, all earlier versions are still there.

<img alt="The versions that an archive keeps, with what each of them has added" src="docs/images/versions.png" width="640">

**Self-extracting archives.** Choose `.furl.exe` for a new one: it unpacks itself on any PC with Windows 10 or 11, for people who do not have Furl. They
choose where it goes in a small window, and you can suggest a file that is opened afterwards, a `setup.exe` for example. Windows usually hides `.exe`, so
they see "photos.furl" with Furl's icon. Furl opens and changes them like any other archive, and opens those of 7-Zip and WinRAR.

<img alt="A self-extracting archive asks where its files go" src="docs/images/self-extracting.png" width="460">

**Installing.** Furl goes into Program Files. The installer has a tick for the right-click menu, for opening `.furl` files with Furl, for offering
Furl under "Open with" for ZIP, 7z, RAR and other archives, and for the `furl` command in the command line (PATH). Untick what you do not want;
the first three are switches in Settings as well. Versions 1.0 and 1.1 were installed for one user, in AppData: such a copy moves over by
itself, and your settings stay in your profile.

**Updates.** At most once a day, when it starts, Furl asks GitHub for the number of the newest version. It sends nothing but its own, and Settings
can switch that off. If there is a newer one a small button appears. Nothing is downloaded before you press it, and nothing
is installed whose signature, size and checksum are not right. Then Windows asks for permission.

## The command line

```
furl a photos.furl D:\Photos          create an archive, or add to it
furl a photos.furl.exe D:\Photos      the same as a program that unpacks itself
furl x photos.furl -o D:\Restored     extract
furl l photos.furl                    list
furl t photos.furl                    test every checksum
furl d photos.furl "old/*"            delete from the archive
furl i photos.furl                    details

furl s work.furl D:\Work              keep another version of a folder: only what has changed is read and stored
furl v work.furl                      list the versions; -v 3 picks one for l, x, t and i
furl f work.furl 1-9                  forget versions and free their space
furl m backup.furl D:                 experimental: keep an image of a whole drive, as administrator; it is extracted as a virtual disk (.vhdx)
```

With `furl s work.furl D:\Work --keep 5`, only the latest five versions are kept. If a folder that you name is missing, or something cannot be read that the archive already has, the new version
has it as it was the last time, and all earlier versions stay. The next complete snapshot with `--keep` trims the history again.

`-1`, `-2` (default) and `-3` choose between fast, balanced and maximum, `-p` sets a password, `furl` alone lists the rest.
A self-extracting archive can be told what to do as well: `photos.furl.exe -s -o D:\Restored` works without a window, `-y` without questions, `-?` lists all.
`--background` lets everything else on the PC go first, for a backup that runs on the side.
Before you pass on a folder: `furl a project.furl D:\Project --links-outside skip` leaves out links in there that lead to something outside of it, and names them.
The exit code is 0 if all went well, 1 if something failed or files had to be left out, 2 if the command makes no sense, and 130 after Ctrl+C.

## Other formats

The name of a new archive decides on its format; the app has a list to choose from.

| | open, extract, test | create, add, delete | passwords |
|---|---|---|---|
| Furl, also self-extracting (`.furl.exe`) | yes | yes | yes, the names are encrypted as well |
| self-extracting archives of 7-Zip and WinRAR | yes | | open |
| ZIP | yes | yes | yes (AES-256; older ones can be opened) |
| 7z | yes | yes | yes, the names are encrypted as well |
| TAR, TAR.GZ, TAR.BZ2, TAR.XZ, TAR.ZST | yes | yes | |
| RAR, ISO, CAB, LZH, WIM, XAR, CPIO, RPM, AR and DEB, ARJ, DMG, VHD, MSI, CHM, UDF, SquashFS, WARC | yes | | open |
| single files packed with gzip, bzip2, xz, zstd, lz4, lzip, lzma, compress | yes | | |

All of them are packed with all cores, which makes TAR.GZ, TAR.BZ2 and large ZIP files several times faster than with the usual
tools. ZIP and GZIP are read by Furl itself. For the rest it uses the library behind the `tar` command that is a part of Windows, and
[7-Zip's](https://www.7-zip.org) `7z.dll`, which comes with Furl. Without that file next to the program most archives still
open, but not encrypted 7z and RAR, archives in several RAR parts, and the rarer kinds. Self-extracting archives need `Furl.sfx`, which has to lie
there as well.

RAR archives can only be made by WinRAR; its licence does not allow anyone else to do that. TAR, ISO, CPIO and AR archives have no
checksums for the contents of files, so nobody can tell if those are damaged. Furl says so when it tests them.

## What it does differently

This is the short version; [How Furl works](docs/HOW-IT-WORKS.md) explains all of it.

- **It opens what is packed already.** ZIP files, app packages, documents, PNG pictures, GZIP, and programs with such data in them hardly shrink with other archivers.
  Furl takes the packed data apart, compresses the contents in its own way, and makes the very same bytes of them again when you unpack. Maximum does that wherever it can,
  Balanced where it is worth the time. If the contents lie beside such a file as well, it takes next to nothing. Maximum does the same with photographs (JPEG), which get a fifth
  smaller. Compressed sound, video, RAR and 7z stay as they are.
- **Many kinds of data, many methods.** In text, frequent words get short codes, and then the letters are put into an order that has
  equal ones side by side and can be undone. The same goes for tables, back to front. In programs, instructions and numbers are packed
  apart from each other. Pictures and sound without compression are foretold from their neighbours, and only the errors are stored.
  Everything else goes through a search for repeats. Samples decide, not file names.
- **Everything runs side by side.** Groups of 256 MB are read, searched for repeats and compressed by all cores at once, and
  written while the rest is still being compressed. Archives come out the same whatever the number of threads.
- **What repeats is stored once**, however far apart it is in the archive: whole files, other versions of them, or parts of a few hundred bytes.
- **Safe with hostile archives.** Every number from an archive is checked, every block has a checksum, names that Windows would
  misinterpret are refused or changed, nothing is ever written outside of the chosen folder, and the reader is fuzzed with
  archives whose checksums are valid.
- **Encryption** with AES-256-GCM, including the names; the key comes from PBKDF2-SHA-512.

## Requirements

Windows 10 or 11 on an x86-64 processor with AVX2 and BMI2 (Intel since 2013, AMD since 2015).

**Linux.** The command line tool runs on the same processors with glibc 2.17 or newer, which nearly every distribution has had since 2014, but not Alpine. `.furl` needs nothing else, and `.zip` can be opened;
to make `.zip`, and for other kinds, it uses `libarchive.so.13` and `7z.so` if the system has them. Archives are the same as on Windows. The rights of files, symbolic links and names that Windows does not take are kept; owners, access lists and
extended attributes are not, and hard links become files of their own.

The app needs a desktop with Wayland, and shows its texts in Noto Sans. It is at home in KDE Plasma: file dialogs, colours, the progress on the taskbar, the menu of Dolphin and dragging files out into
any folder are those of the desktop; others have most of that. `Background` takes systemd to leave the processor to others. It does not look for new versions by itself, does not talk to screen readers
yet, and has no input methods as they are needed for Chinese or Japanese.

Memory for several gigabytes, with 32 threads: up to 2.4 GB to compress at `-1`, 2.8 GB at `-2` and 4.3 GB at `-3`, and up to 2.2 GB to extract. With
four threads (`-t 4`) compressing takes 1.3, 1.9 and 2.8 GB. Smaller inputs need less. If files far apart have much in common, extracting takes up to a
quarter of the free memory in addition, 4 GB at most; with less it only takes longer.

## Limits

- New archives need Furl 1.5 or later; older versions say so. Furl opens all archives that older versions have made.
- One archive is one file; Furl opens archives in several parts but does not make them.
- What makes an archive self-extracting takes 1.9 MB. It needs the same processor as Furl does. Windows warns about programs from the internet that nobody
  has signed; whoever has a certificate can sign them like any other program.
- Links in archives of other kinds are not extracted; the list of files that were left out says so. Changing a TAR or ZIP archive
  keeps them, and everything else that Windows does not know, like owners and modes, as it was. 7z archives with links in them
  can only be read.
- On Windows, links are followed: what they lead to goes into the archive. If that lies outside of what you have chosen, the app asks first, and on the command line `--links-outside skip` leaves such links out. Those that lead to nothing, to a whole drive or back to a folder that they lie in are left out, and Furl names them, unless
  what they lead to is packed anyway. Behind a link to a folder, each place that others lead to comes once. Other names of the same file (hard links) become files of their own, which take next to
  no space in the archive.
- If a part of an archive is damaged, to extract all of it stops there. Files that do not depend on that part still come out if you name them, or choose them
  in the app. There is no recovery record.

## Building

Needs [Rust](https://rustup.rs) (rustup takes the version from `rust-toolchain.toml`), the C++ build tools of Visual Studio with a Windows SDK (for
the linker, the C runtime and the resource compiler) and PowerShell 7. The installer also needs [Inno Setup 6](https://jrsoftware.org/isinfo.php).

```
.\build.ps1 -ProgramsOnly       target\release\FurlApp.exe, furl.exe and Furl.sfx
.\build.ps1                     also what people get, in dist\: a folder, the same as a ZIP file, and the installer
cargo test --profile sizes      the tests, a few minutes
```

[HOW-IT-WORKS.md](docs/HOW-IT-WORKS.md) explains the engine in plain words, [CLAUDE.md](CLAUDE.md) how the source is organised,
[DEVELOPMENT.md](docs/DEVELOPMENT.md) how to test and measure, [FORMAT.md](docs/FORMAT.md) the format and [DESIGN.md](docs/DESIGN.md) the app.
The history includes the C++ implementation used through version 1.1.1.

The [roadmap](docs/ROADMAP.md) tracks work in progress. The [research notes](docs/RESEARCH.md) cover past trials, and the
[compression dream sheet](docs/DREAM-SHEET.md) lists ideas for smaller archives and lower memory use at the same speed.

## Contributing

Reports of files that Furl gets wrong are welcome, and so are small corrections, from people and from AI agents. [CONTRIBUTING.md](CONTRIBUTING.md) says what helps, what a pull request has to show, and what looks like a mistake here and is none.

## Licence

Furl is under the [MIT License](LICENSE). `THIRD-PARTY-NOTICES.md` lists what others have contributed to the programs, with their licences.

It comes with `7z.dll` from 7-Zip by Igor Pavlov (https://www.7-zip.org, where its source code is, too). 7-Zip is licensed under the
GNU LGPL, some parts under BSD licenses, and its code for RAR may not be used to make a program that creates RAR archives. See
`third_party/7-Zip/License.txt`, which has to go along with the library.
