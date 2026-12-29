# Working on Furl

Building, testing, measuring and releasing. How the source is organised, and the rules for it, stand in [CLAUDE.md](../CLAUDE.md) and in the files of that name in the folders below `crates`.

## Building

What it takes stands in the [README](../README.md#building). The flags of all builds are in `.cargo/config.toml` (static C runtime, AVX2).

```
.\build.ps1 -ProgramsOnly        target\release\FurlApp.exe, furl.exe and Furl.sfx; takes minutes, because all code is optimised as one
.\build.ps1                      what people get, in dist\: folder, ZIP file, installer (Inno Setup 6), and the package for Linux
./build-linux.sh                 the tool for Linux alone, in dist\: furl-<version>-linux-x64.tar.gz; in Git Bash or on any Linux, with nothing but Rust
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
python tools/disks.py FOLDER...  changes and extracts archives with the real program on other disks than the tests do: a pool, a memory stick, a network drive; ten seconds each. After
                                 changes to how files are opened, locked, made or replaced, and before a release
cargo test --profile sizes -p furl-tests --test formats rar        a single test (or tools/suite.py --only rar); in the dev profile the codecs are too slow
python tools/fuzz.py             the stages of the fuzzer side by side, 40 seconds each; with --guard every block of memory ends at a page that nobody may touch
cargo fuzz [--quick] [--seconds N] [--seed N] [--only attacks|codecs|archives|folders|versions|images|formats] [--guard]
                                 one after the other; a failure prints the command that repeats it
.\tools\image-test.ps1           images of a drive that is in use, for real: makes a virtual disk as drive X:, and Windows mounts what comes out; administrator rights
.\installer\test.ps1 [-Only NAME]     installs, updates and removes "Furl Test", with a part of the registry for itself, also over a copy of 1.1.1 (old.iss);
                                 administrator rights and what build.ps1 has made. Only needed if the installer, the updater or the entries in Explorer have changed
cargo test -p furl-app -- --ignored --nocapture online       the updater asks the real GitHub instead of a pretended one
```

Without Python: `cargo fmt --all --check`, `cargo test --profile sizes`, and `cargo clippy --workspace --all-targets --features furl-app/mock,furl-tests/fuzz -- -D warnings`, and `cargo fuzz --quick`. GitHub runs these and a
little more for every pull request.

Unit tests stand beside what they test. `crates/furl-tests/tests` looks at the engine from outside: `archives` (whole archives through the public interface), `versions` (archives that keep them), `images` (of drives; Windows and Linux
as witnesses), `codecs` (each by itself), `formats` (archives of other kinds: made here, by hand, old, hostile and damaged) and `inside` (pool, memory, mapped files). `FURL_TESTS=long` makes them thorough, `FURL_SEED=5` gives them
other contents, `FURL_WITHOUT_7ZIP=1` leaves everything to the library of Windows. The test in `crates/furl-cli/tests/cli.rs` that starts a self-extracting archive needs `Furl.sfx` beside `target\sizes\furl.exe` and says so when it is
not there.

### What a test has to show

**What has been packed is unpacked, to files as well, and compared byte by byte.** Neither "it was packed" nor the size of an archive says that anybody can open it. Furl 1.5.0 went out with a mistake that made archives nobody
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
  Look for the reason, with many copies of the test at once.
- **What works by itself has to work together.** A declined link, a drive that is away and `--keep` were each tested, and together they lost the last copy of a file. Whatever has to do with which files get into an archive
  that keeps versions belongs into `links_and_all_else_together` in `tests/versions.rs`: it makes folders, links, drives that come and go, names that are left out, open files, listings that break off and cancelled jobs at random, and compares every version with
  what a simple walk through the folders finds. After changes there: `python tools/suite.py --only together --seeds 2-60`.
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

tells within seconds whether it still compiles. WSL shares the processors with Windows, so `tools/benchlock.py` is for `wsl.exe` as well.

### Looking for a crash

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
| Is a whole program quicker? | `python bench/ab.py a 9 silesia.tar "old\furl.exe -2" "new\furl.exe -2"` lets builds take turns, the only way to see a few percent on a busy PC |
| Where does the time go? | a furl.exe built with `--features trace`, `FURL_TRACE=log.txt furl.exe a x.furl input`, then `python tools/trace.py log.txt` shows what every thread did when |
| How fast is each codec by itself? | `cargo run --release -p furl-tests --bin bench -- files...` |
| How does Furl compare with 7-Zip and zstd? | `python bench/compare.py input...`: size, time and memory, and whether `-2` reaches the goal; with `--quick` it takes the results of the others from `bench/others.json` |

The profile `sizes` checks every number for overflow and is not optimised across crates: never time with it.

**Judging.** Changes are judged by every set, not by the sum. `bench/sets.json` lists the test data: `tune` for choosing, `check` only for confirming what was chosen. Whoever looks at the latter while choosing spoils them. The data lies in the
folder `FURL_DATA`, with master copies in `corpora\`; `python tools/corpora.py check` tells whether it is what it was, `restore` brings it back. It is not public, because other people have rights in some of it. What
[docs/BENCHMARKS.md](BENCHMARKS.md) says about the sets is enough to make similar ones.

## Benchmarks

The README always shows current ones. Whoever changes size, speed or memory measures again with `bench/compare.py` and brings `README.md` and `docs/BENCHMARKS.md` up to date in the same change, with the version that was measured.
`--json docs/benchmarks.json` writes the numbers down, and `python bench/chart.py` draws the chart of the README from them (`docs/images/benchmarks-light.svg` and `-dark.svg`): nobody writes numbers into it by hand. All sets in the chart have to be
measured with the same number of processors. `python bench/when_quiet.py UNTIL FURL.exe` makes the final numbers on a PC that others use, too: every set waits until the rest of the PC is quiet.

## Releases

Only the owner of the project makes them, because only they have the key.

The version stands in `Cargo.toml` alone; what is new in it stands in `CHANGELOG.md`, which the app shows. `release.ps1` builds the commit that is checked out in a folder of its own on the system drive, tests it, and signs a manifest of the installer
(version, size, SHA-256) with `keys/update-signing-private.pem`. With `-Publish` it pushes and makes the release on GitHub, with `-Quick` it only runs the tests of the app, for a small fix there that touches nothing else.

- Programs for others come from `build.ps1`. It builds `-p furl-app -p furl-cli` and nothing else: cargo joins the features of all it builds at a time, and the engine's `testing`, with which memory can be refused, is for the fuzzer alone. It also takes
  the paths of this PC, with the name of its user, out of them.
- The installer works for everybody who uses the PC. All it wants to have done in Explorer or to an old copy it leaves to the app, see `docs/DESIGN.md`.
- A new version of the format, or codecs that make something new, need examples in `crates/furl-tests/tests/released`, made with the released program (`make.py` there).
