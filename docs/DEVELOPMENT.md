# Working on Furl

Building, testing, measuring and releasing. How the source is organised, and the rules for it, stand in [CLAUDE.md](../CLAUDE.md) and in the files of that name in the folders below `crates`.

## Building

It takes [Rust](https://rustup.rs) (rustup takes the version from `rust-toolchain.toml`), the C++ build tools of Visual Studio with a Windows SDK (linker, C runtime, resource compiler, MakeAppx), PowerShell 7, and [Inno Setup 6](https://jrsoftware.org/isinfo.php) for the installer. The flags of all builds are in `.cargo/config.toml` (static C runtime, AVX2).

```
.\build.ps1 -ProgramsOnly        target\release\FurlApp.exe, furl.exe, Furl.sfx and FurlMenu.dll; takes minutes, because all code is optimised as one
.\build.ps1                      what people get, in dist\: folder, ZIP file, installer (Inno Setup 6), and the package for Linux
./build-linux.sh [--arm64]       the tool for Linux alone, in dist\: furl-<version>-linux-x64.tar.gz or -arm64; in Git Bash or on any Linux, with nothing but Rust
./build-linux.sh --app           the app for Linux with the tool and install-linux.sh, in dist: furl-app-<version>-linux-x64.tar.gz; on Linux, with Python and pkg-config as well. And an AppImage, if target/appimage has the tools that the script names
cargo sizes -p furl-cli          target\sizes\furl.exe, 8 seconds after a change: for everything but timing. Tests and fuzzer are built like that, too
cargo build --profile quick -p furl-cli       target\quick\furl.exe, for timing: nearly what people get, in a minute instead of six
```

Keep builds, test data and temporary files on an ordinary NTFS disk, not in a pool of StableBit DrivePool: that hangs the whole PC if several threads map the same file. It says that it is NTFS, so ask
which driver runs it.

## Testing

```
python tools/check.py            THE ROUND BEFORE EVERY COMMIT: format, all lints and all tests at the same time, one to two minutes; shows only what is wrong.
                                 --fuzz [SECONDS] and --sizes OLD.exe for more
python tools/suite.py            all tests side by side, a minute; --only NAME,... for some. TEMP has to lie on an ordinary disk
                                 --seeds 2-41 for the same with other contents, once for each of these numbers
python tools/selftest.py         whether the tools themselves notice what is wrong; a part of check.py. Whoever changes how a tool decides that something is right adds a mistake there
python tools/app-test.py         the app's self-test, its parts side by side: 30 seconds instead of 140; with NAMEs for some of them. After every change to the app
python tools/readers.py          whether Python and 7-Zip read what Furl makes and changes, and Furl what they make: names, contents, dates, empty folders; two seconds, part of check.py
python tools/disks.py FOLDER...  changes and extracts archives with the real program on other disks than the tests do: a pool, a memory stick, a network drive; ten seconds each. After
                                 changes to how files are opened, locked, made or replaced, and before a release
cargo test --profile sizes -p furl-tests --test formats rar        a single test (or tools/suite.py --only rar); in the dev profile the codecs are too slow
python tools/fuzz.py             the stages of the fuzzer side by side, 40 seconds each; with --guard every block of memory ends at a page that nobody may touch
cargo fuzz [--quick] [--seconds N] [--seed N] [--only attacks|codecs|archives|leftovers|folders|versions|images|formats] [--guard]
                                 one after the other; a failure prints the command that repeats it
.\tools\image-test.ps1           images of a drive that is in use, for real: makes a virtual disk as drive X:, and Windows mounts what comes out; administrator rights
.\tools\boot-test.ps1            the same for a whole disk with a small Windows on it (EFI and BIOS): virtual PCs start from every version that comes out; administrator rights, Hyper-V
.\installer\test.ps1 [-Only NAME]     installs, updates and removes "Furl Test", with a part of the registry and a package of its own, also over a copy of 1.1.1 (old.iss);
                                 administrator rights and what build.ps1 has made. Only needed if the installer, the updater or the entries in Explorer have changed
.\tools\windows-test.ps1 -Iso FILE [-Before FILE]     Furl on another Windows: installs it in a virtual PC over an earlier version, works with it, updates it while it is open and removes it, ten minutes in
                                 which nobody has to do anything. Before every release with the oldest Windows that Furl is for, see "Releases"; administrator rights, Hyper-V, what build.ps1 has made
python tools/sanitize.py         codecs, archives and damaged files under AddressSanitizer, four minutes; after changes to code that is `unsafe`, and before a release
cargo test -p furl-app -- --ignored --nocapture online       the updater asks the real GitHub instead of a pretended one
```

Without Python: `cargo fmt --all --check`, `cargo test --profile sizes`, and `cargo clippy --workspace --all-targets --features furl-app/mock,furl-tests/fuzz -- -D warnings`, and `cargo fuzz --quick`. GitHub runs these and a
little more for every pull request.

Unit tests stand beside what they test. `crates/furl-tests/tests` looks at the engine from outside: `archives` (whole archives through the public interface), `versions` (archives that keep them), `images` (of drives; Windows and Linux
as witnesses), `codecs` (each by itself), `formats` (archives of other kinds: made here, by hand, old, hostile and damaged) and `inside` (pool, memory, mapped files). `FURL_TESTS=long` makes them thorough, `FURL_SEED=5` gives them
other contents, `FURL_WITHOUT_7ZIP=1` leaves everything to the library of Windows, and with `FURL_OLD_LIBRARY=1` that one can do no more than the one of Windows 10. `windows10` runs all of `formats` like that, every time. The test in `crates/furl-cli/tests/cli.rs` that starts a self-extracting archive needs `Furl.sfx` beside `target\sizes\furl.exe` and says so when it is
not there.

### Test requirements

**Round-trip tests must extract files to disk and compare them byte for byte with the originals.** Neither "it was packed" nor the size of an archive proves that anyone can open it. Furl 1.5.0 shipped with a bug that made archives nobody
could open, although hundreds of tests packed and unpacked: none of them had the same pictures in several places. So:

- **New kinds of data also lie in several places, with other neighbours each time.** `a_folder()` and `with_relatives()` (`crates/furl-tests/src/relatives.rs`) make such folders: copies of which some files are gone, another head, no
  end, several files in one like the image of a disc. Whoever teaches the engine a new kind adds it there, to `Kind` (`content.rs`), and to `files_in_several_places` and the fuzzer's stage `folders` by that.
- **At all levels, with one group and with several** (`SmallGroups`), after adding files, and from every version: that goes other ways through the code each time.
- **Something is there already.** Whatever writes files is also tried over older ones, with a damaged archive, and cancelled in the middle: then what is there has to be old or new, never gone.
- **Take the correction out once** and see that the test fails. That is how it came out that the reader, which takes the damaged archives of 1.5.0, hid the very mistake that the test was for.
- **The packer is checked with strict rules, whoever opens an archive may be lenient.** `can_be_opened()` in `archive/writer.rs` reads every new archive before it takes its place. Whatever old archives are forgiven must not be
  forgiven there.

- **On other disks as well.** What NTFS can do is not what every disk can do. For some hours before 1.5.6 was done Furl could change no archive on a pool of disks, because it had the old one open itself while it replaced it; nearly 350 tests on an
  ordinary disk had been good. `never_map` and `pretend` make tests on an ordinary disk go the ways of others, and `tools/disks.py` tries real ones.
- **"Went well alone" is a finding, not a success.** `suite.py` runs once more what has failed, because a busy PC makes some tests wait too long. But the two that said so before 1.5.6 were real: a change to an archive that got lost in one of thirty runs, and only under load.
  Look for the reason, with many copies of the test at once. And it only counts if every test of the program had come to an end the first time: one that crashes in the middle has said nothing about the others.
- **What works by itself has to work together.** A declined link, a drive that is away and `--keep` were each tested, and together they lost the last copy of a file. Whatever has to do with which files get into an archive
  that keeps versions belongs into `links_and_all_else_together` in `tests/versions.rs`: it makes folders, links, hard links, copies, drives that come and go (also between the listing and the reading), two inputs of one name, ordinary archives that begin to keep versions, names that are left out, open files, listings that break off and cancelled jobs at random, and compares every version with
  what a simple walk through the folders finds. After changes there: `python tools/suite.py --only together --seeds 2-60`.
  It cancels jobs after a time, so the same number can go another way when the PC is busy: what "went well alone" is repeated with many copies at once, and the test log lists the operations that led to the failure.
- **Many contents, not only the usual ones.** Contents are made up by chance, but always the same by default, so tests that pass every day say nothing about a folder in thirty. Furl 1.5.0 to 1.5.2 could not take some versions
  out of an archive: 7 of 200 contents showed it, and nobody had tried them. Before a release, and after changes to versions, copies or what is packed in files: `python tools/suite.py --only versions --seeds 2-41` (six minutes), and the other
  groups with a few numbers. What fails says with which one, and `FURL_SEED=number` shows it again. That takes the same test program: machine code in the contents comes from the program itself, so another build has other contents. A test
  that fails on GitHub and not here is no matter of luck: look for it with `--seeds 2-200`.
- **With checks for numbers that overflow.** The profile `sizes` has them and turns on every `debug_assert!`, the fuzzer as well; releases do not. A size of -1 went into the list of copies and was only noticed when the archive could not be
  read. Where a codec is to wrap around it says so (`wrapping_add`): never turn the checks off for that.

- **Never a link to a drive, not even in a folder for tests.** Whoever clears that folder away later may go through the link and empty the drive. `where_links_lead` judges such links by their paths alone.

### Linux

Everything builds there as well: `cargo test --profile sizes -p furl-engine -p furl-cli -p furl-tests`, `cargo fuzz --quick`, and clippy with the same three packages; the app by itself, `-p furl-app --features mock`, with the same
`--shot`, `--selftest` (without the tests of the real window) and `--monkey`. That needs `gcc`, and for the
archives of others `libarchive13t64` and `7zip` (so they are called in Ubuntu 24.04). In WSL copy the sources to its own disk first (`rsync -a --delete --exclude /target /mnt/... ~/furl/`): the disks of Windows are slow there and never
mapped, and `target\` of Windows stays as it is. Without anything of that on the Linux side, `tools/linux/tests.sh` in Git Bash builds all tests on Windows and runs them in WSL, in four minutes. On Windows

```
cargo check -p furl-engine -p furl-cli -p furl-tests --features furl-tests/fuzz --all-targets --target x86_64-unknown-linux-gnu
```

tells within seconds whether it still compiles. The kernels are written in the instructions of x86-64. On ARM64 the same names stand for code of our own (`base/simd`), and the feature `portable` takes that on x86-64, too:
`python tools/suite.py --features furl-engine/portable` runs all tests with it, which takes a quarter of an hour. Whoever changes `base/simd` does that. WSL shares the processors with Windows, so `tools/benchlock.py` is for `wsl.exe` as well.

### Android

The engine and `furl` run on Android from version 9 on, and `android/` is the app. What Linux needs of the system serves Android as well (`base/system/linux`, `archive/io/linux`), and `android.rs` declares what the crate `libc` leaves out.
`./build-android.sh` builds `furl` for phones (ARM64), `./build-android.sh x86_64` that for the emulator, and `./build-android.sh x86_64 test --profile sizes --no-run -p furl-engine -p furl-cli -p furl-tests` the tests, which `adb push` takes to
`/data/local/tmp`. A shell there may do more than an app: apps have a list of system calls, and may start programs only from the folder of their package's libraries. So whoever changes something about files or threads tries it from inside a package, too.
Only `.furl` is meant to work so far: the libraries for other archives are not there, and Android's C library knows no old character sets.

The app is written in Kotlin with Jetpack Compose. `gradle :app:assembleRelease` in `android/` makes the package for phones, signed with the key of the PC that makes it, and `:app:assembleDebug` one that also runs in the emulator; `ANDROID_HOME` says where the SDK is.
Gradle has `cargo` build the engine. `crates/furl-android` is the way from one to the other: a single function that takes and gives bytes, whose other side is `Native.kt`. Colours, the kinds of files, the stripes and the roll are those of the app for the PC;
`Look.kt`, `Archive.kt` and `Roll.kt` follow `theme.rs`, `archive_model.rs` and `roll.rs`, so whoever changes one looks at the other. An archive comes as an open file, `/proc/self/fd/12`, for an app may not open it by its name.
Files that are to be packed are lent (`archive/io/linux/lent.rs`): the app says what they are called, and opens each of them when the engine gets to it, on threads that wait for that. Groups are smaller than on a PC, by the memory there is (`fit_into_memory`), so an archive made on a phone is
another one than that from a PC, and a little larger. What takes a while goes on in a service with a notification, `WorkService.kt`.
Files that the picker or another app has lent to the window can only be read while that is there. So the service gets them as well, and folders are kept until the app starts anew: without that, files were left out when somebody wiped the app away while it packed.
Whoever changes something there tries just that, with files that are opened late (`adb shell am stack remove` with the number of the task).
Android has no list of kinds of files that an app could add to, neither for a name nor for an icon. The manifest offers the app for whatever is called `.furl`, and for all streams of bytes, since most file managers call it that; what is something else is refused with a sentence.
Things go to Download/Furl, or to a folder that somebody has chosen (`Place.kt`). In Download and Documents the engine writes there itself. Everywhere else, as on a memory card, only the system may do so: then it all comes into being in the cache of the app and is copied
from there, without the dates of the files, which the system takes from nobody. An archive is changed where it is if the app may put a file beside it; `/proc/self/fd/12` tells where that is. If not, as with one that another app has brought, the app offers to change a copy in Download/Furl.
It never writes over an archive that it cannot replace in one step. Before a change everything that has the archive open has to let go of it (`let_go`, `Archive.letGo`), or the lock of an open file keeps versions from being deleted. Pictures come out of the archive straight into memory (`Pictures.kt`), one at a time.
The words are in English and Hungarian (`res/values`, `res/values-hu`), whichever comes first among the languages of the system, and English if it knows neither. Dates and numbers follow the words (`speakOneLanguage`); a new language needs its `language_tag` for that, and a place in `localeFilters`.
With room for two columns (`isWide`) there is more beside the lists. Try that with `adb shell wm size 1600x2560` and `wm density 280`, and `reset` both afterwards. Until the first block is done the engine says 0 bytes, and the app says that it is getting ready instead.
The shortcuts on the icon (`shortcuts.xml`) and the tile in the quick settings (`Tile.kt`) start `MainActivity` with an action of its own; `adb shell cmd statusbar add-tile` and `click-tile` try the tile.
The search is that of the app for the PC (`Query.kt`, `names.rs`), and so are the order of lists (`Order.kt`, `archive_model.rs`) and the settings, as far as they mean something on a phone. The licences on the page about Furl are `LICENSE`, `THIRD-PARTY-NOTICES.md` and `android/licences`; a new library belongs into the second.
The emulator's translator for ARM64 programs knows no `F_OFD_SETLK` and crashes now and then when a program ends: believe its x86-64 side.

### Crash investigation

What crashes only under `cdb` is no mistake of Furl: it mixes up AVX registers of new threads (docs/RESEARCH.md, "Looking for mistakes"). Look for it without a debugger, with `--guard`.

## Measuring

Wrap every timing run and every program that keeps all processors busy in `python tools/benchlock.py [--limit S] [--memory GB] -- command`: one at a time on this machine, a little above normal priority, and ended after 90 seconds.
It also undoes the lowest disk and memory priority that programs started from a background session inherit, with which timings mean nothing and tests seem to hang while the disk is busy.

| Question | Answer |
|---|---|
| What does a change to a codec do to sizes? | `python tools/lab.py sizes --tests runs,lz2,...`: within seconds what every set gains or loses, to the byte. It replays what the archiver has handed to each codec (recorded with `lab.py record`, once more whenever something before the codec has changed) |
| And to its speed? | `python tools/lab.py keep NAME`, then `python tools/pairs.py OLD NEW`: two builds, block by block in turns, to half a percent |
| Do two builds make the same archives? | `python tools/same.py A.exe B.exe` |
| By how much do whole archives differ, and can each be unpacked? | `python tools/sizes.py NEW.exe OLD.exe`, in a few minutes |
| Is a change worth it, all in all? | `python bench/trial.py OLD.exe NEW.exe --sets NAME,... --levels 2,3 -n 5`: size, both times and the peak of memory in both directions for every set by itself, builds in turns, everything unpacked and compared. `--threads 4,8,16`, and `--data FOLDER --work FOLDER` for all of it on another disk |
| And for tables of numbers, which the sets hardly have? | `python bench/tables.py FOLDER` makes some, always the same ones, also some whose rows come again and several versions of one. Whoever changes `codec/columns` or how it is chosen tries them at every level |
| What is all the memory for? | with `--features trace` as below, `python tools/ram.py log.txt` shows the course of it and which stage had what at the moment when most was in use |
| Is a whole program quicker? | `python bench/ab.py a 9 silesia.tar "old\furl.exe -2" "new\furl.exe -2"` lets builds take turns, the only way to see a few percent on a busy PC |
| What has the archiver decided? | `cargo run --profile quick -p furl-tests --bin blocks -- ARCHIVE [--each]`: how much went which way, and what that left of it |
| Where does the time go? | a furl.exe built with `--features trace`, `FURL_TRACE=log.txt furl.exe a x.furl input`, then `python tools/trace.py log.txt` shows what every thread did when |
| How fast is each codec by itself? | `cargo run --release -p furl-tests --bin bench -- files...` |
| How does Furl compare with 7-Zip and zstd? | `python bench/compare.py input...`: size, time and memory, and whether `-2` reaches the goal; with `--quick` it takes the results of the others from `bench/others.json` |
| ... and with CompressionAlgo? | `sh bench/compressionalgo/build.sh FOLDER` makes a program for Windows from its sources, then `python bench/compare.py --algo FOLDER/fast.exe input...`. It has no licence: measure it, and take nothing from it |

The profile `sizes` checks every number for overflow and is not optimised across crates: never time with it.

**Judging.** Changes are judged by every set, not by the sum. `bench/sets.json` lists the test data: `tune` for choosing, `check` only for confirming what was chosen. Whoever looks at the latter while choosing spoils them, and some of them have been (`go.tar` and `photos2` decided
about limits). So there are three more, which `tools/wide.py` has made of files of 600 installed programs and development kits, and of small public files for what no program brings along (`bench/downloads.json` has
their addresses, licences and checksums, `python tools/wide.py fetch` gets them):

| | |
|---|---|
| `wide` | 173 kinds of data, 279 MB, from CSV and SQL over fonts, textures, neural networks and programs for eight processors to camera RAW, maps, genomes and disk images. Until 28 December 2026 there were 162: results from before that are about these. Every kind is a set of its own (`wide/csv`) and counts the same. `tools/sizes.py NEW OLD --sets wide` takes ten seconds for a level |
| `micro` | the same with a single file of each, 12 MB: two seconds, for trying things out |
| `blind` | the same kinds, 246 MB, but other files, from other programs or other public sources. Only for changes that are finished: one has to name it, whoever does is written down in `blind.txt` beside the data, and the tools only tell what comes out of all of them together |
| `wide2`, `blind2` | 56 more kinds, 85 and 60 MB, collected on 29 December 2026 from public test files with free licences: 3D models, scientific formats, databases, event logs, old Office files, whole Linux programs with symbols and more. They are separate, so that older numbers for `wide` and `blind` stay comparable, and follow the same rules |

`tables` is what `bench/tables.py` makes. The data lies in the
folder that `git config furl.data FOLDER` names once for all worktrees, or `FURL_DATA`, with master copies in `corpora\`; `python tools/corpora.py check` tells whether it is what it was, `restore` brings it back. It is not public, because other people have rights in some of it. What
[docs/BENCHMARKS.md](BENCHMARKS.md) says about the sets is enough to make similar ones.

## Benchmarks

The README always shows current ones. Whoever changes size, speed or memory measures again with `bench/compare.py` and brings `README.md` and `docs/BENCHMARKS.md` up to date in the same change, with the version that was measured.
`--json docs/benchmarks.json` writes the numbers down, and `python bench/evidence.py` makes all graphs of the README and the `BENCHMARKS` pages from them, the sentences and tables with numbers, and the tables of the [dream sheet](DREAM-SHEET.md): nobody writes a measured number into these by hand. The pages begin with graphs that anybody understands, plain bars from zero with a number on each, a sentence or two on what they show, and tables folded away below: that is how the owner wants them. Where 7-Zip or zstd is ahead stands on the dream sheet, with a plan for each: what has none yet
shows up there by itself, and `bench/behind.py` is the place to write one. All sets in a graph have to be
measured with the same number of processors. `python bench/when_quiet.py UNTIL FURL.exe` makes the final numbers on a PC that others use, too: every set waits until the rest of the PC is quiet.

## Releases

Only the owner of the project makes them, because only they have the key.

The version stands in `Cargo.toml` alone; what is new in it stands in `CHANGELOG.md`, which the app shows, written as [CLAUDE.md](../CLAUDE.md#rules-for-every-change) says. `release.ps1` builds the commit that is checked out in a folder of its own on the system drive, tests it, and signs a manifest of the installer
(version, size, SHA-256) with `keys/update-signing-private.pem`. With `-Publish` it pushes and makes the release on GitHub, with `-Quick` it only runs the tests of the app, for a small fix there that touches nothing else.

- **Before a release Furl has to run on the oldest Windows that it is for,** Windows 10 1809, which is LTSC 2019: `tools/windows-test.ps1` tries that with a trial version of Microsoft. Whatever Furl asks Windows for, an old one may not know it, and its answer looks like any other. From 1.2.0 to 1.6.1 no
  Furl started there, whatever processor the PC had, and nobody had noticed.
- Programs for others come from `build.ps1`. It builds `-p furl-app -p furl-cli` and nothing else: cargo joins the features of all it builds at a time, and the engine's `testing`, with which memory can be refused, is for the fuzzer alone. It also takes
  the paths of this PC, with the name of its user, out of them.
- The installer works for everybody who uses the PC. All it wants to have done in Explorer or to an old copy it leaves to the app, see `docs/DESIGN.md`.
- `Furl.msix`, `FurlMenu.dll` and `Furl.png` bring Furl into the right-click menu of Windows 11. They are in the installer only: a copy that somebody has unpacked could not use them.
- A new version of the format, or codecs that make something new, need examples in `crates/furl-tests/tests/released`, made with the released program (`make.py` there).
