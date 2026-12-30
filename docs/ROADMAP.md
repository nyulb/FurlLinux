# Roadmap

What Furl is to become, what is being worked on, and what was decided. What is new in each version stands in [CHANGELOG.md](../CHANGELOG.md), ideas for smaller archives on the [dream sheet](DREAM-SHEET.md), and what trials have shown in [RESEARCH.md](RESEARCH.md).

**The goal:** one level, Balanced (`-2`, the default), that makes smaller archives than 7-Zip at its strongest and is no slower than zstd at its default. It is a direction for every decision, not a condition for being done.

**The other levels:** Fast (`-1`) always beats zstd at its default, in size and in both times. Maximum (`-3`) is much smaller than 7-Zip and still many times as quick. Ultra (`-4`) is as small as people have patience for, and nobody gets it without having asked for it.

**How we work:** every kind of data counts, not the sum. What is chosen with some data is confirmed with other data. What does not help is left out, and its numbers are written down. Every archive that a released version has made can be opened for ever.

## Now

**1.6 is out** since 29 December 2026: version 5 of the format, Ultra, smaller archives at all levels.

## Next

**Smaller archives, for all kinds of files.** First where 7-Zip or zstd is better today; the [dream sheet](DREAM-SHEET.md#what-comes-next) has the list.

- [ ] Programs at Balanced: blocks that copy from each other, and a better search for a few megabytes
- [ ] Old Word files at Maximum
- [ ] Text of Wikipedia at Balanced: enwik8 is 5 % larger there than with 7-Zip Ultra (the owner on 29 December). Chosen with the rest of enwik9 and with other languages, so that enwik8 stays a test that Furl was not made for
- [ ] Source code in one TAR file, and large texts at Ultra: larger blocks to sort, and what bsc-m03 does better behind the sort (the owner on 29 December)
- [ ] Photographs at Balanced, textures of games, tables with prices: version 6 of the format

**The app**

- [ ] Quicker still: archives with a million files, the first rows of a very large folder at once, what the window costs a running job
- [ ] Go back to an earlier version of a folder by writing only the files that are different
- [ ] See what has changed between two versions
- [ ] Test a new archive right after packing, for those who want to be sure

**Everywhere**

- [ ] [#18](https://github.com/rockenrooster/Furl/issues/18): processors without AVX2, with the same download. That goes back to 2009, and many cheap laptops of today have none either. Furl looks at the processor and loads a second build of itself; archives are the same, and most things take 10 to 20 % longer there. Being built, for the next version. The author of [#16](https://github.com/rockenrooster/Furl/pull/16) tries it on such a PC before it is released
- [x] 7z archives that were made with additional codecs for 7-Zip (the owner on 29 December): with Zstandard they open since 1.6, and a method that Furl does not know is no longer called damage. Brotli, LZ4, LZ5, Lizard, Density and ZPAQ are not known yet
- [ ] Tell faulty memory from a damaged archive: a file whose checksum does not agree is unpacked once more, and if it is right then, Furl says that the memory of the PC may be faulty. While 1.6 was measured, exactly that cost an afternoon
- [ ] Archives on a disk with bad sectors: everything that can still be read comes out
- [ ] Repair damaged archives: some percent more in an archive, from which Furl makes damaged places good again
- [ ] An own decoder for `.lz4`, so that no other library is needed for it
- [ ] [#13](https://github.com/rockenrooster/Furl/issues/13): somebody who speaks Chinese reads the translation

**Numbers that people believe.** Done: data that Furl was not made with, 14 public collections, 13 programs, memory, processor time, few cores.

- [x] Graphs in the same design for all tables of the three benchmark pages (the owner on 29 December)
- [ ] What each part of Furl brings, switched off one at a time
- [ ] From 1 KB to 100 GB, and a million files (`bench/scale.py`)
- [ ] Repeat the public benchmark on a PC that has nothing of ours
- [ ] Results of others, good and bad ones

## Known gaps

**Backups with several folders of the same name**

- If one of them is away while files of the same name change again and again in the other one, at most twice as many old copies stay in the newest version as there are folders. The others are in earlier versions, which `--keep` leaves alone as long as that lasts.
- A file that is replaced by one with the same name, size and date passes for unchanged. `--read-all` reads everything. The same goes for a new file in one folder that looks like that of another folder which is away. Version 6 of the format could note which folder each file came from.

**Other programs that change something at just the wrong moment**

- On Linux, a folder that becomes a link while Furl extracts into it. On Windows, a link that is changed between the question about links and the reading.
- Between the last look at a file that is to be replaced and the replacement.
- On disks that cannot replace an open file, and on Linux disks without `RENAME_NOREPLACE` and hard links. Copies of Furl on the same PC wait for their turn, but not those in Linux containers with a network of their own.

**Not there yet**

- Linux: the app, owners and access lists, extended attributes, hard links, the graphics card, packages for distributions.
- Drive images: writing one back to a drive, FAT, exFAT and ReFS without their free space, and a single file out of the image of a whole disk. Nobody has tried them on a real drive of many hundred gigabytes.
- Self-extracting archives cannot keep versions.

**Not tried, or not known**

- If a disk refuses to read a place, Furl ends there: it cannot tell a bad sector from a drive that has gone.
- How long it takes to ask many files for size and date on a cold disk or a network drive.
- The entry in the Windows 11 menu on many different PCs.
- Two tests with a graphics card fail on a virtual Windows 10 without a real card.

## Decisions

**The format**

- New archives have the newest version that they need: 5 now, and 6 only if something is in them that needs it. Older versions of Furl say that they are too old.
- Changing an archive keeps what is packed already as it is.

**The levels**

- Ultra is an option that is off: a switch in the settings, `-4` on the command line. It takes up to eight times as long to extract as Maximum, and people are told so.
- Text is foretold letter by letter at Ultra alone, because whoever unpacks has to do that work again.
- Balanced opens packed files only as far as it is quick; Maximum opens everything.

**The programs**

- The menu of Windows 11 comes with a package that nobody has signed. If a later Windows refuses it, the entry is still in the old menu.
- The library of Windows opens rare kinds of archives, `7z.dll` the rest. No further library: somebody would have to follow its security fixes.
- Linux has the command line tool. The app is made of parts of Windows.
- Drive images are an experiment and stay as they are for now.

**Working together**

- `main` is what has been released, `dev` the next release, `experimental` what is not ready.
- A pull request that we solve in our own way stays open until its issue is fixed.
- No code from projects without a licence that allows it, such as [CompressionAlgo](https://github.com/Dizzident/CompressionAlgo), whose ideas have led to Ultra.

## For the owner

- For how many cores is the goal meant? Balanced packs as quickly as zstd with 16 cores, but takes longer for most data with 12 or fewer ([numbers](BENCHMARKS.md)). More speed would cost size.
- `furl.exe` alone, without the `7z.dll` that comes with it, takes the one of an installed 7-Zip. Version 22.01 crashes with some damaged ZIP files, and Furl with it. Is Furl to refuse old ones?
- A signature for the programs, so that Windows does not warn: SignPath signs open source for nothing if they accept the project, Certum takes from 69 euros a year.
