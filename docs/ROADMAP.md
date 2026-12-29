# Roadmap

This roadmap tracks work in progress, plans and decisions. The [compression dream sheet](DREAM-SHEET.md) lists experiments to try for smaller archives
and less memory at the same speed. [Research notes](RESEARCH.md) give the results of past trials, including the [measurements behind these tasks](RESEARCH-2026-12-24.md).

**The goal.** One level, `-2` (the default), that makes smaller archives than 7-Zip -mx9 and packs and unpacks faster than zstd at its default. It is not
reached everywhere and may not be for a long time: it is the direction for every decision, not a condition for being done. Where `-2` is far ahead on one side, that lead is spent on the other.

**The other levels** (the owner on 25 December 2026). `-3` may be slower than zstd, but has to be much smaller than 7-Zip and still much faster than it. `-1` has to beat zstd at its default always: smaller, and faster in both directions.

**Rules for this work.** Changes are judged by every data set, not by the total, and confirmed on data that was not used for tuning. What does not deliver is
written down with its numbers and left out. New versions open every archive that a released version has made; older versions of Furl do not have to open
new ones. Pushing and releasing is left to the owner.

## Where to go on (26 December 2026)

**Three branches** (the owner on 26 December 2026): `main` is what has been released, `dev` is what the next release will have, and `experimental` is what is not good enough for that yet. Work on `dev`; whatever needs more than a few days or another version of the format begins on `experimental`.
`dev` can be released at any time: nothing gets there without its tests, and `experimental` takes over what `dev` has.

**1.5.1 and 1.5.2 have been published** on 26 December: 1.5.1 because of archives that nobody could open, see task 13, and 1.5.2 with the corrections that came out of the pull requests (see below) and of the owner's audit of 1.5.1, all seven findings, see task 14. 1.5.3 followed the same day: versions that could not be taken out of an archive, see task 15. 1.5.4 has the pause, see task 12, and 1.5.5 links on Windows and what the audit of 1.5.4 has found, see tasks 16 and 17.

**1.5.6 has been published** on 28 December, on the owner's word: the right-click menu for any number of files, meters, everything that is known about a job when it is done, a compact look, links that lead out of a folder (wished for by the
author of #10), background mode, and corrections. Its archives have the size of those of 1.5.0, and it takes no longer. The version is raised, the installer has been tried with a real setup (`installer/test.ps1`), and `CHANGELOG.md` has all that is new.
After that, an external review (task 18) and the first six [tests that were missing](#tests-that-are-missing) led to a dozen corrections on the same day. Two of these mistakes were in what had been published before: a password protects nothing that is added to an archive without one (since 1.0.0, tried with 1.0.0 to 1.5.5), and no version can be added any more
once a file has come back under an earlier name (since 1.5.0).

**Not answered yet:** issues #13 and #14 and pull request #15, see [Requests](#requests). Pull request #10, which asked for links to be left out, is closed since 27 December: 1.5.5 follows them instead, and 1.5.6 asks about those that lead outside.

**No speed limit:** the owner on 26 December 2026: it is not in scope for this project. Issue 11 is closed, the pause is what came of it (task 12).

**The version after that** takes what is on `experimental`. The three parts of it were branches of their own, and what is said here of a branch goes for its part:

1. **`png-lines`** (up to d1f50b5, a finished step). At `-3` pictures get 8.1 % (the half to choose with) and 6.2 % (the half to check) smaller, `py` 0.9 % and `py.tar` 1.5 %; no set gets larger, and `-1` and `-2` make the same archives to the byte. Still to be written: its line in
   `CHANGELOG.md`.
2. **Check `tuning`** (up to 8a514ad, on top of `png-lines`): additions to the coder of LZ (a warm start for its models, and places in records), described in `FORMAT.md` there. 294 tests and all lints pass. Both branches together against `towards-the-goal`, every archive tested: at `-3` 24 of 36 sets
   get smaller (`silesia.tar` 0.6 %, `py` 1.7, `py.tar` 2.1, `go` 0.6, `sil-sao` 5.6) and none larger; at `-2` 24 get smaller and 2 larger (`photos2` 0.06 %, `e-js` 0.08); at `-1` 11 smaller and none larger. Missing: times in both directions, above all at `-2`, which is only level with zstd for `packages`
   and `media.tar`: what makes it slower there stays out. An experiment is out again (it is in 1dd740a: the fraction of a prediction as a context for samples). It is worth 0.1 to 0.2 % for sound, but only the new format of sound may use it: as it was, archives of released versions could not be read.
3. **Finish `mixing`** (up to e5f3b48): a codec that foretells text by many contexts, for text at `-3` alone. It works in whole archives, each of them tested: `py` 12.8 % smaller, `py.tar` 11.7, `go` 11.4, `go.tar` 11.0, `silesia.tar` 2.3, `x64` 0.1. 291 tests pass. (The message of commit 1265d0d says less than there
   is.) What is missing:
   - clippy has one complaint, in `direct.rs`, line 713;
   - sizes of all other sets: none may get larger by more than 0.05 %. Text goes there only if that saves 5 % or more;
   - times: `furl x` of `py`, `py.tar`, `go` and `go.tar` must not take longer than with 7-Zip on 16 cores (`py.tar` 0.66 s). If other lanes get in the way, the mixed blocks go first in the `Agenda`. Memory in both directions;
   - hostile input: the fuzzer (codecs and archives) does not know the codec yet, only `damaged_input` in `tests/codecs/mix.rs` tries it. Sizes, states and positions have to be checked, no table may be read beyond its end, and cancelling has to work;
   - the same bytes on every processor: tables are constants or made with integers alone, and so is everything that decides about a bit. The number of blocks must not depend on the number of threads. To be checked; then a frozen example as for the other codecs;
   - `FORMAT.md`, `CHANGELOG.md`, `CLAUDE.md`, `tools/trace.py`, `bench`, the size of `Furl.sfx`, Linux.

   It changes the same files as `tuning` (`classify.rs`, `direct.rs`, `group.rs`, `thorough.rs`), so merge `tuning` into it first. What each part of the model is worth stands in `RESEARCH.md` of that branch, "Mixing contexts for text"; `experiments/mix` is the scratch program it comes from (kernel: `src/lean.rs`) and
   goes in the end.

**All three are together on `experimental`** since 26 December, with everything from `dev`. 314 tests and all lints pass there. What the merge has shown: the fuzzer knows the codec of `mixing` only by name now, and `fuzz --seed 3 --only versions --case 570` fails: when versions are forgotten in an archive that is damaged, the assertion
in `encode_group` ends the job as a mistake of Furl instead of calling the archive damaged.

**They need version 5 of the format.** With 1.5.0 version 4 is out and must stay as it is, `frozen-samples.bin` and `frozen-photos.bin` included. The branches still call what they add version 4. So `LATEST_VERSION` becomes 5, whatever asks for `version >= LATEST_VERSION` today because 1.5.0 has it
asks for 4 from then on, and changed codecs get another `Vintage` (`index.rs`). `released_archives` has examples made by 1.5.0 and finds out if that goes wrong.

**Pull requests #1 to #8 and #10, and issue #9 on GitHub** came on 25 December, from audits of 1.4.1. The owner wants every claim checked, also for whether it fits the project; valid improvements are welcome. All have been checked by now, by reading and where possible by trying. Nothing of their code has been taken or run.
All are answered and closed since 27 December, as is #12. What is right has been corrected, in 1.5.0 or 1.5.2:

| | What was right |
|---|---|
| #1 | a crash (1.4.2), and archives that could not be unpacked (1.5.0) |
| #2 | the updater closed a request from another thread, which WinHTTP forbids |
| #3 | memory of a task that is full to the last byte (Linux only), and sizes that overflow |
| #4 | a write that writes nothing would go on for ever |
| #5 | more than 999 parts, a missing part, two passwords in one ZIP archive, contradicting checksums, `7z.dll` loaded without need |
| #6 | a list that was sorted without being prepared for a lack of memory, and empty blocks of DEFLATE that could not be cancelled |
| #7 | libraries beside the program, and fields that are switched off but could be changed by a screen reader |
| #8 | `-y` that opened files, typed passwords (1.5.0); replacing without asking, `-t`, an empty `-o`, one temporary file for the settings of all windows, half a symbol in a hidden password, clearing up while the window waits |

What is not taken, and why:

- **#10 as a whole:** it leaves out every file with a reparse point. Links are only one kind of those: on a volume with deduplication nearly all files would be missing. Links as links, as on Linux, would be another thing.
- **#4:** links in the folder that things go to are the owner's own, and cloud folders have the same mark. Equal names in the index may come from Furl 1.1, which could not write some names as they were. Payloads that overlap are refused already, a drive can be packed from its root, and the search among the entries goes by the order that they have.
- **#5:** `7z.dll` beside the program comes first, because that is the one it was tested with.
- **#6:** no more than 1,024 sections or 4,096 empty blocks: object files and valid GZIP files have more. Checks in the innermost loops cost time and change nothing. Searching the same code again and again does not happen, and a picture that is too wide is packed in another way. Prices that overflow: no difference on 36 sets.
  Functions by binary search and relocations in portions save memory for odd files only.
- **#2:** 200 lines for what takes 60. Checking the installer's path would stop updates for profiles that lie on a network path.
- **#7:** `--below` stays in the released program, `installer/test.ps1` needs it.
- **#8:** settings that cannot be read would never be saved again. The loop that is said never to end does end.
- **#3:** what is said about a disk that fails is right, but costs nothing except memory.

Not decided: a mistake in a job of the app leaves its window working for ever (#8), and devices in 7z archives become empty files (#5).

**For version 5 of the format** (#9): a longer context for encrypted blocks (kind, start of the group, number of the block), and the header as part of the context of the index. Neither is a hole: a group would need 65,537 blocks for every byte, blocks have checksums in the encrypted index, and whoever changes the header without the password
can only keep the archive from opening, or lead to an earlier index that is still in the file.

## Requests

- [x] Links that lead out of the folders that somebody has chosen (discussion of [pull request 10](https://github.com/rockenrooster/Furl/pull/10)). On `dev` since 28 December: the app asks once, before it writes anything, and shows what they lead to.
  The command line goes on as before, but says so; `--links-outside skip` leaves them out and names each. Nobody has been told on GitHub yet.
- [x] Background mode, as in 7-Zip and WinRAR (the owner on 28 December). On `dev`: `Background` beside `Pause`, and `--background`. [What it does for others](RESEARCH.md#beside-other-programs-28-december). The window stays; WinRAR's goes to the notification area.
- [ ] [#13 — Simplified Chinese interface](https://github.com/rockenrooster/Furl/issues/13). Add a language setting and support Simplified Chinese (`zh-CN`) in the app.
  Check menus, dialogs and error messages on Chinese Windows. Keep filename and archive encoding behaviour unchanged.
- [ ] [#14 — Windows 11 context menu](https://github.com/rockenrooster/Furl/issues/14). Make Furl available directly in File Explorer's main right-click menu.
  Verify that users can start compression from a selection of files or folders without opening “Show more options”.
- [ ] [#15 — Processors that have AVX but no AVX2](https://github.com/rockenrooster/Furl/pull/15): Intel's Sandy Bridge and Ivy Bridge, AMD's Bulldozer. A pull request against `dev` since 28 December, with a second build of Furl for these; `furl.exe` and the app start that one
  if they find such a processor. It has been read here, but neither tried nor answered. First the owner decides whether Furl is to support them at all. Then there is to check:
  - **It would be there twice.** On `experimental`, `base/simd` takes the place of the same instructions already, for ARM64, and in the same way: one of 32 bytes is two of 16 (`wide`). Both change the import in the same 37 files, so only one can stay. With the 16-byte instructions of x86-64 below
    `wide`, a build for these processors may take little more than that. Tests that compare every instruction with the real one are there as well.
  - **What its author could not measure:** whether everything is as quick as before with AVX2. Of 325 tests 13 fail on the author's PC, 12 of them because the library of that Windows cannot make 7z and TAR.XZ files, as the text says.
  - **A program that starts another one beside it,** before anything else runs: who may have put `furl-avx.exe` there, and what Ctrl+C does.
  - **Who gets it.** The installer, the updater and `release.ps1` know nothing of the second build. Whoever has it would be offered updates without it.
  - **How to test it before every release.** Nobody here has such a processor, so that takes an emulator.

## Tests that are missing

The owner's list of 28 December 2026, from a check of `main` and `dev` against a long list of what programs of this kind go wrong with: 22 proposals. The first six are about lost data and about contents that somebody gets to see who should not. They were worked through on the same day, and five of them were mistakes of Furl; the sixth was right, but its test found another one. The other 16 have not been tried yet. Use files that are made
for it, and wait for something that can be observed instead of for a time when several jobs run at once. What turns out to be a mistake of Furl gets a line in `CHANGELOG.md`.

### Protect existing files and backups
- [x] **Make sure `-p` protects the result.** Try `a` and `s` with `-p` on an existing unencrypted `.furl`, and an explicitly empty `-p` on creation. Reject unsupported requests without changing anything. If encryption succeeds, opening without the password must fail and the correct password must restore every expected file.
  *Where:* `cli.rs`, `Writer::new` and `Writer::go_on`
  **Tried on 28 December with 1.5.6, and it is a mistake of Furl:** `a` and `s` with `-p` for a `.furl` archive that has no password store everything openly, say nothing and end with 0. An empty `-p` makes an ordinary archive without a word. ZIP files are right: there the new file is protected.
  **Corrected on `dev`:** the engine refuses that for `update`, `snapshot` and `image`, so in the app as well, before anything is written; the command line refuses an empty one for `a`, `s` and `m` with 2. Tests: `a_password_for_an_archive_without_one`, `passwords` in `cli.rs`.
- [x] **Protect files that appear after the overwrite check.** After one extraction checks a path, let another job create the file. Resume the first under the default noninteractive policy and under `-s`. For Keep both, occupy the proposed numbered name instead. Preserve the other job’s bytes in each case and verify the resulting names and status.
  *Where:* `files_that_are_there_already` and `FileTarget::place_for`
  **It was a mistake of Furl, for all kinds of archives; corrected on `dev`:** such a file was replaced, also at the numbered name of Keep both. Now a file only gets a name that is free, and otherwise whoever decides is asked again (`FileTarget::make_new`). Test: `files_that_come_after_a_look`.
- [x] **Open only the file the self-extractor actually wrote.** Start with an unrelated file matching the suggested name, size and timestamp. Choose Skip or Keep both. The mock host must never open the old file. With Replace and explicit approval, check that it receives the newly extracted file. Use inert test data throughout.
  *Where:* `staged_tests::self_extracting` and `open_unpacked`
  **It was a mistake of Furl, corrected on `dev`:** size and time decided. Now the job remembers what somebody has said about that file (`Job::another_stays`). After Keep both nothing is opened, the new one under its number neither. Tested there with Skip, Keep both and Replace, once and for all.
- [x] **Keep the last backup after an incomplete directory listing.** During a snapshot with `--keep 1`, add and remove entries, then inject a directory read error partway through the listing. Verify that files the scan missed retain their last good copies and that history stays available. A complete retry must capture the additions and deletions before trimming history.
  *Where:* `links_and_all_else_together` and the fuzzer’s directory-read faults
  **Furl was right:** everything in that folder stays as the version before has it, and so do all versions. Test: `a_listing_that_breaks_off`; listings also break off in `links_and_all_else_together` now.
  **But there was a mistake beside it, corrected on `dev`:** what cannot be read, but was reached through another link the time before, was lost with the version before. Test: `another_way_to_what_nobody_can_read`.
- [x] **Catch lost updates to ordinary archives.** Have two CLI processes add distinct files to the same ordinary `.furl` from the same starting state. Repeat with a reader holding it open. Every reported success must survive reopening. A refused writer must report failure. Readers must see a complete state.
  *Where:* `two_at_once` and `cli.rs`
  **It was a mistake of Furl, for all kinds of archives; corrected on `dev`:** of five programs that added a file at the same moment all reported success, and the files of two were gone. Now whoever changes an archive holds a lock on it (`Original`), which nobody who only reads
  it notices, and looks once more before the new one takes its place. New archives of the command line never replace one that somebody else has made meanwhile. Tests: `several_at_the_same_moment` in `cli.rs`, `several_that_change_the_same`, `an_archive_that_others_change_meanwhile`.
  *What is left:* some disks cannot replace a file while it is open, so there the lock has to go for just that moment. Other copies of Furl on the same PC wait for their turn meanwhile; one on another PC, and other programs, could still come in between. At first Furl was in its own way there and could change no archive at all, which no test noticed: `tools/disks.py` tries that on
  real disks from now on. Tried on NTFS, on a pool of DrivePool and on the folders of WSL, but not on FAT, exFAT or the drive of another PC.
  The folders of WSL also showed a mistake that all published versions have had since 1.2.0: where Windows gives files no numbers as on NTFS, an archive in the folder that it packs got into itself the second time. Corrected on `dev`: there it is known by its place (`Identity`).
- [x] **Recheck a link when its target changes.** On Windows, change the target of a link while the app asks about it. Never include bytes from a newly reached folder without approval. On Linux, change a destination subfolder to a link after the initial check. Verify that no file or metadata changes outside the chosen tree. Keep both trees inside the test folder.
  *Where:* `links_behind_links` and `links_inside`
  **Windows was half right, the rest is corrected on `dev`:** a changed link was noticed after a yes to the first question, but not after a no, nor after the second one: then files were read from the new place. Test: `links_that_change_while_somebody_is_asked`.
  *What is left:* a link that is changed after the last question and before its files are read, and on Linux a folder that becomes a link while Furl extracts into it. Both take somebody who may write to these folders at just that time. To look again before every file would only make the
  gap smaller. Really closing it takes other functions of Linux for every file (`openat2`, `renameat2` and `fchmod` with open folders, from Linux 5.6 on), which is a task of its own.

### Recover from errors
- [ ] **Protect prior output when a write fails.** Simulate a full disk while writing and during finalization, deny the final rename, or lock the destination. For encrypted output, also fail the request for random bytes. Require a reported failure, unchanged sources and prior output for the affected file, and no abandoned temporary files. Clear the fault and verify a complete retry.
  *Where:* `failing_system` and `older_files_stay_until_new_ones_are_complete`
- [ ] **Reserve temporary names safely.** Force two jobs to choose the same temporary name, then repeat with an unrelated file already there. Require a fresh name or a clear failure. Neither job may truncate, replace or clean up a file it did not create.
  *Where:* `NewFile::new` in `archive/io/mod.rs`
- [ ] **Handle short I/O and interrupted calls.** Make reads and writes complete only part of a request. On Linux also interrupt a call with `EINTR`. Compare every byte after retry. A zero-byte write with data left must produce an error without hanging or publishing incomplete output.
  *Where:* `fuzz/system/linux.rs` and `fuzz/system/windows.rs`
- [ ] **Prove that undamaged files can still be recovered.** Make an encrypted `.furl` with a file spanning blocks, a copy that depends on it and an independent file. Damage a late block shared by the first two. The integrity check must fail. The independent file must still extract byte for byte. Neither affected file may replace an older copy. Cancel a clean extraction mid-file and check for leftover partial plaintext.
  *Where:* `damage`, `parts_of_an_archive` and `SmallGroups`
- [ ] **Delete the last entry and use the archive again.** Start with one empty file. Replace it, delete it, reopen the archive and verify an empty listing and a successful integrity check. Add it back and compare bytes. A CLI deletion naming both a real and a missing entry must leave the archive untouched.
  *Where:* `changes` and `cli.rs`
- [ ] **Protect history from invalid CLI arguments.** Try negative and overflowing version numbers, invalid `--keep` counts and overlapping `f` ranges. Bad input must leave every version intact. Valid overlaps may only remove the requested versions. Test `-s` and `-y` in both orders and require the existing destination to survive.
  *Where:* `snapshots` and `exit_codes`

### Read what other systems write
- [ ] **Read small entries beyond 4 GiB.** Make a sparse ZIP64 fixture with a first entry at offset zero, tiny entries straddling 2 GiB and 4 GiB, and the directory above 4 GiB. Verify the listing, integrity check and selected bytes. Delete all but the last entry and verify its bytes again. Removing the earlier entries avoids copying the sparse gaps.
  *Where:* `file_of_unknown_size` and `zip_files_of_all_kinds`
- [ ] **Restore a real tree in both directions between Windows and Linux.** Compare extracted `.furl` trees to explicit expectations for each OS. Include composed and decomposed Unicode names (NFC and NFD), case variants, an empty directory, a Linux link and representable dates past 2038 and 2106. Account for every rename or refusal. Also check the Windows System attribute on a Windows round trip.
  *Where:* `released_archives`, `peculiar_files` and `system::attributes_of`
- [ ] **Check what Linux actually creates.** Extract synthetic TAR entries under a restrictive `umask`. Check the ordinary executable’s bytes and mode, verify that privileged bits stay clear and confirm that the extractor reports unsupported device entries without creating them. Use archive records only.
  *Where:* `tar_archives` and `links_modes_and_locks`
- [ ] **Read encrypted archives split across numbered parts.** Divide an encrypted 7z file so its metadata spans two parts. Check selective extraction first. Then omit the last part, damage a part, swap two, duplicate one or substitute one from an unrelated archive. Opening or testing must report damage. Compare every recovered file with its original.
  *Where:* `archives_in_parts`
- [ ] **Verify foreign formats with a second reader.** Have Furl create and update archives. Read ZIP and TAR.GZ with Python’s `zipfile` and `tarfile`, and 7z with 7-Zip. Reverse the direction with the same small tree. Compare names, contents and supported metadata, including empty directories.
  *Where:* `archives_we_make` and `updates`

### Exercise the CLI and long-running jobs
- [ ] **Interrupt the real CLI at a prompt and during work.** Use a test terminal. Submit a long Unicode password that spans several input reads. In separate runs, send Ctrl+C at the password prompt and repeated interrupts or Linux `SIGTERM` during extraction. Check exit 130 on cancellation, restored echo, no password in captured output, accurate progress and intact prior files.
  *Where:* `cli.rs`, `console::answer` and `on_cancel`
- [ ] **Check terminal output and early pipe closure.** Put control characters in names and comments. Check `l`, `i`, `v` and diagnostics for unescaped terminal commands or extra listing rows created by a name. Close the reader during a long listing. The CLI should exit promptly with an error.
  *Where:* `plain`, `put` and `exit_codes`
- [ ] **Check resource cleanup across repeated failures.** In one warmed-up process, alternate successful, cancelled and failed jobs, including worker failure. Track live allocations, file handles, threads and temporary files after each batch. In a child with a low open-file limit, exhaust it, release the handles and retry. Require bounded counts and a correct final extraction.
  *Where:* `failing_system`, `faults_come_back` and `watch.rs`
- [ ] **Exercise GPU fallback with work outstanding.** Limit the fake card to one slot, refuse further allocations and delay one result while the CPU finishes other blocks. Separately simulate a timeout and cancel with a block in flight. Verify byte-exact fallback, bounded shutdown, release of the helper and a successful next job in the same process.
  *Where:* `Pretended`, `with_a_graphics_card` and `Program::GoesOn`
- [ ] **Run unsafe decoder paths under AddressSanitizer.** Add an opt-in Linux run of the codec tests and reproducible decoder fuzz cases under AddressSanitizer. Exercise cleanup after errors as well as valid decoding. Keep the existing guard-page checks and turn any reproducible finding into a regression test.
  *Where:* `tests/codecs` and `fuzz/codecs.rs`

## Tasks

| | | state |
|---|---|---|
| 0 | Version 4 of the format as common ground, archives of released versions as tests, `tools/suite.py` | done |
| 1 | A faster and more accurate test loop | done |
| 2 | Gaps in the packer at `-3`: lists of GUIDs and hashes, shorter trials | done |
| 3 | `-2` towards the goal: py, packages, py.tar, media.tar, bigfolder | done but for `py.tar`, see below: smaller than 7-Zip and no slower than zstd on eight of the nine sets in `docs/BENCHMARKS.md`, measured with the virus scanner off. Silesia and `packages` are level with zstd at packing, all others are ahead |
| 4 | New kinds of data: JPEG, sound with 24 bits and floats, lines of PNG, then tuning of the models | JPEG and sound done and merged: photos 19 to 27 % smaller than with 7-Zip at `-3`, sound with 24 bits and floats smaller than the research file thought possible. Lines of PNG finished on branch `png-lines`, tuning works on branch `tuning`: both for the version after 1.5.0, see above |
| 5 | Snapshots: many versions of a folder in one archive | done and merged |
| 6 | Drive images | done and merged, experimental for now (the owner on 25 December): no more work or tests go into it before somebody uses it. Tried with administrator rights on a virtual disk of 3 GB that was in use, with a locked file: 4,604 of 4,604 files are the same in both versions, Windows mounts the VHDX and finds no errors (`tools/image-test.ps1`) |
| 7 | Vulkan as an experiment | done and merged: unpacking 1 GB of text 1.3 to 1.5 times as fast, 3 GB 1.7 to 1.8 times, so it stays |
| 8 | A release for Linux (added by the owner while the others were under way) | done and merged: engine, command line tool, tests, fuzzer and package. Never tried on a PC that runs Linux itself, only in WSL |

What the goals for the other levels leave to do, after the tasks above:

| | | state |
|---|---|---|
| 9 | `-1` always ahead of zstd | done as far as it is up to Furl: smaller on all 34 sets that were measured, by 0.4 to 49 %, and two to five times as quick to pack. Unpacking is quicker, too, twice as quick for folders of thousands of small files. But there the virus scanner of Windows holds up programs that nobody has signed: with it Furl takes as long as tar and zstd, or longer (see `RESEARCH.md` and "For the owner") |
| 10 | `-3` much smaller than 7-Zip everywhere | works on branch `mixing`, not finished, for the version after 1.5.0, see above: a codec that mixes contexts, for text at `-3`. go, go.tar, py and py.tar get 11 to 13 % smaller, which is 10 to 24 % smaller than with 7-Zip |
| 11 | A quicker way to work on Furl (added by the owner on 25 December: within reason) | done: the usual round of format, lints and tests takes a minute and a half instead of five, with one command (`tools/check.py`). Tests and fuzzer are built incrementally and without optimisation across crates (8 seconds instead of 112 after a change in the engine), and the longest tests come first, each in a process of its own (55 seconds instead of 100). Once more on 26 December, with the same tests: 78 seconds became 66 to 75. A run of some tests alone (`--only`) wrote down that a whole program takes no time, so the next full run began it last; one test ran on alone in the end and is in two parts now; and `small_blocks` waited for 13 seconds where it takes 4. 16 at once is still the best number, neither 8 nor 20 or 24 are quicker, as all processors are busy. What is left is work: every job starts as many threads as there are processors, however little it has to do. With eight processors for each test the whole run takes a fifth less, but then no test uses all threads any more. To start them only when there is something for them to do would be the better way, for people as well; that is a change of `base/pool.rs` that nobody has tried |
| 12 | A pause for disks that get too much at once ([issue 11](https://github.com/rockenrooster/Furl/issues/11), added by the owner on 26 December) | the pause is done, in 1.5.4: `StopToken` has `pause()` and `resume()`, and whoever asks `stopped()` waits there. On 16 cores everything stands still after 0.2 s at most, but for making TAR.ZST (0.3 s, as for cancelling). Memory and open files stay taken, and what Windows has taken over already still goes to the disk. The command line tool has no pause. There will be no speed limit, see above |
| 13 | No archive that nobody can open | done, in 1.5.1: the mistake that pull request 12 has found, tests that have the same files in several places, and a look at every new archive before it takes its place. 1.5.1 also has shorter guides, and `CONTRIBUTING.md` |
| 14 | The owner's audit of 1.5.1: seven ways to lose data or to get something else than one has asked for | done, in 1.5.2, each with a test that fails without its correction. Older files stay until new ones are complete (also if somebody cancels, and for TAR.GZ until its checksum at the end agrees); an archive never replaces itself; a source that is missing stays as it was in the version before, and `--keep` waits; `furl x` in a script replaces nothing without `-y`; one definition of what belongs to a folder (`Family`); `-v` is for reading alone; `-x` goes for named files as well. On the way: the first arrow key in a text field went to the beginning, in all versions |
| 15 | Versions that could not be taken out of an archive, or not be added | done, in 1.5.3. Three causes, all since 1.5.0, each with a test that fails without its correction: a group that has nothing of its own left was asked for "nothing", which meant everything; copies of one to three bytes got a size below zero when they were shortened; and a file that goes on like the notes about a packer was copied from there, so that the notes had no room when the group was packed again. The check before a version counts has caught all of them, so nothing was lost, but it failed every time. A test on GitHub showed the first one because its program, and so its contents, had changed. Since then tests and the fuzzer run with checks for overflows, and `tools/suite.py --seeds` tries many contents |
| 16 | Links on Windows lose their contents | done, in 1.5.5. Windows says that a link has 0 bytes, and what has 0 bytes is never opened: so every link to a file became an empty file in `.furl` archives, since 1.0.0, without a word. `facts_of` and `list_folder` now ask what is behind a link, also for its date, or versions would miss changes. Links to folders are followed as with 7-Zip: those that lie in what is packed all are, but of those behind another link each place comes once (`Links` and `Entered` in `io/scan.rs`). The first attempt (1417b34) went through all of them, and 25 parts of a project that have links to each other were more than it could ever finish. What is left out is told, each place once. `links_at_random` tries circles, links across, to nothing and in versions, with 40 other contents as well. Tried by hand: drives without a letter, whole shares, links into the network and on it, links of WSL (those that only Linux can follow are told as left out), and how OneDrive marks its files, which are no links |
| 17 | The owner's audit of 1.5.4: a locked file or folder that a new version lost or had in an old state, names that Windows tells apart and Furl did not, a file that got the date of a folder, `furl t` without `-t`, folders of ZIP files without an entry of their own | done, in 1.5.5, each with a test. What cannot be read comes from the version before, and no longer from the one that is most alike. `--keep` waits then, and only then (`Stats::stale`): a link that has never led anywhere, or a file that is always locked, must not keep all versions for ever |
| 18 | An external review of 1.5.6 before its release (28 December 2026): a snapshot that dropped the last copy of a file when somebody declined another link, folders left out with `-x` that came in through links, archives that had themselves in them, and five tools for tests and benchmarks that took failures for success | done, all of it real, in 1.5.6, each with a test that fails without its correction. The review asked for one test in which links, missing drives, files that are left out, versions that are forgotten and jobs that are cancelled come together: `links_and_all_else_together` in `tests/versions.rs` does that at random and compares every version with what a simple walk through the folders finds. It found two more mistakes at once, both older: a file that came back under an earlier name got the place in the archive that its contents had under another name by then, and no version could be added any more; and when a drive went away in the middle, its files counted as deleted. What the review says about images of whole disks concerns `experimental` |

## Research list

- **Context mixing at the speed of a block sort: [CompressionAlgo](https://github.com/Dizzident/CompressionAlgo)** (found by the owner on 25 December 2026). An engine in C that tries on samples how to read data (text, records, columns of numbers, rows of a picture, sound, streams of DEFLATE)
  and foretells it with a dozen contexts whose guesses are mixed, much of it with AVX2. Its author's own numbers, not checked here: 101 files that it was not made with, a megabyte of each at most, come out 4.5 % larger than with paq8px, which takes thousands of times as long. On whole
  files it is 10.9 % behind paq8px, on programs and source code 35 to 58 %. One large file is packed at 17 to 61 MB/s on 12 threads and unpacked at 18 to 150, one thread does 5 to 50.
  - *What it would mean for `-3`.* The twelve files of Silesia one by one: 32.7 MB there, 41.8 with Furl `-3`, so 22 % less. Star catalogue -54 %, database -36, chemical tables -33, source code (samba) -28, programs (mozilla) -21, dictionary -13, English prose -11, a DLL -7.
  - *The price.* Mixing takes as long to unpack as to pack. Furl `-3` unpacks Silesia at 540 MB/s now, 7-Zip at 125.
  - *What to take from it.* Ideas, but no code and no tables: the project has no licence. Its findings (`prototype/FINDINGS.md`) say what each idea was worth and what was tried in vain. Early versions lost data, as the author says.
  - *A first trial of our own* (25 December): contexts of one to six bytes, word, column and a match model, with today's words replaced and blocks of 4 MB, make text blocks 14 % (py), 15 % (go) and 17 % (samba) smaller than `-3` does now. Without any thought for speed.
  - *First step.* A codec of our own on the models of `cdf.rs`, with a match model, contexts of one to six bytes and words, and two layers of mixing, tried in the lab on the recorded blocks of go, go.tar, py and samba. It is worth going on if source code gets 10 % smaller than with `-3` now, with
    packing at least ten times as fast as 7-Zip and unpacking no slower than 7-Zip. Numbers in columns (star catalogue, database) are the second step.

## Decisions

- **Version 4 for everything new** (task 0). New archives are always of the latest version, there is no search for the oldest one that would do any more. All
  that these tasks add to the format goes into version 4, as no released version of Furl knows it yet. Every group says of which *vintage* the codecs were
  that made it (`Vintage` in `index.rs`): an update keeps old groups as they are, so both kinds stand next to each other in one archive.
- **Self-extracting archives of older versions** get the program of this version when they are changed. The old one in front could not read what they become.
- **The version is 1.5.0 from here on**, because `Furl.sfx` is told from older ones by that number.
- **Linux: the command line tool and the engine first.** The app is made of Direct2D, DirectComposition and Explorer, none of which is there.
- **Where the time of `-2` goes into files that are packed already** (task 3). Finding out what a packer did and doing it again takes 80 ns for every byte of content, on
  one thread, and saves about a fifth of the packed bytes. So `-2` opens the streams with the least content for a packed byte first, up to 16 MB and an eighth of the files'
  size, and none with more than 64 times as much. `-3` opens everything as before.
- **Large folders at `-2`** (task 3) were packed twice as fast as with zstd and got 36 % larger than with 7-Zip. That lead is spent now: they go the thorough way with settings that
  save time, 17 % smaller than with 7-Zip and still quicker than zstd in both directions.
- **`py.tar` stays as it is.** Everything that makes it smaller costs two to three times the processor time, and there is none left: zstd needs 0.15 s for it. `RESEARCH.md` says what it would take.
- **A crash of released versions came up on the way:** extracting folders of several groups with version 1.4 can end with an access violation. Archives are not damaged. The fix is in this branch
  and has been released alone as 1.4.2.

- **Mixing contexts at `-3`** (task 10) takes as long to unpack as to pack. With 16 cores the text of a 100 MB tar file takes 0.5 s, and 7-Zip needs 0.7 for that file, `-3` until now 0.25. With 16, 8 and 4 threads it is 1.0, 1.3 and 2.8 s, so a small
  PC unpacks source code more slowly than with 7-Zip. That is accepted, because `-3` is for the smallest size and packs many times as fast as 7-Zip everywhere; but text only goes there if that saves 5 % or more. Whoever wants to unpack often takes `-2`.

## For the owner

- **For how many cores does the goal of `-2` count?** "No slower than zstd at its default" was measured with 16 cores, and holds there on eight of the nine sets. The published numbers come from a PC with 12 cores since 28 December 2026. There `-2` unpacks quicker than zstd nearly everywhere, but takes 5 to 40 %
  longer to pack on six of the nine, and with 8 cores longer on eight of them ([numbers](BENCHMARKS.md#the-number-of-cores)). zstd uses four threads by default, Furl all of them, so this is no loss of version 1.5.6. To reach it with 8 cores would cost size, or need quicker code for the same size.
- **Is Furl to refuse old versions of 7-Zip's library?** `furl.exe` by itself, without the `7z.dll` that comes with it, takes the one of an installed 7-Zip. That of 22.01 crashes with some damaged ZIP files (PPMd), and Furl with it. The one that comes with Furl says that the file is damaged.
- **A signature for the programs** would make Furl quicker for many small files. The virus scanner of Windows looks longer at files from programs that nobody has signed: 0.6 ms for each file from Furl and 0.63 from 7-Zip, 0.38 from Python and
  0.41 from Windows' own `tar.exe`, which are signed (4,498 files, one after the other). After the first thousand files it gets worse: 11,476 files take 9.2 s with the scanner and 2.7 without. That takes a certificate, which costs money every year.
- **What `release.ps1` publishes now:** the package for Linux as well. For that the PC needs Git for Windows in its usual place, and Rust downloads the target `x86_64-unknown-linux-gnu` once. The checks on GitHub have a second job
  for Linux, which has never run, as nothing has been pushed.

## Left out so far

- **Images of drives:** never tried on a physical drive or on one of many hundred gigabytes; no restore that a PC could start from; partitions with FAT, exFAT or ReFS are taken as a whole, with their free space; the drive is read as a whole every time; shadow copies that are on it already come along; the image of an unlocked BitLocker drive is only
  protected with `-p`; they are not in the app, and a single file only comes out after the whole disk has been extracted. On Linux only files with the contents of a disk work.
- **Versions:** `-2` does not look whether the contents of packed files are known already before it decides what to open. Self-extracting archives cannot keep versions.

- **Linux:** the app; making self-extracting archives without `Furl.sfx` from the package for Windows; owners, access lists, extended attributes and hard links; the graphics card (WSL has none to try it with); Alpine, ARM, and packages for
  distributions. In WSL packing takes 1.5 to 1.9 times as long as on Windows, zstd as well; nobody has looked closer.
