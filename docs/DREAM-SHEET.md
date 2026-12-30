# Furl compression dream sheet

What would make Furl better: smaller archives, in the same time or less, with less memory, for all kinds of files that people keep. First comes where others are ahead today, because that is worked on first. Then what each level is to reach, what has come of earlier ideas,
and what is still open.

`bench/evidence.py` writes the tables with measured numbers after every [benchmark](BENCHMARKS.md), so they are never out of date. The plans and aims in them stand in [`bench/behind.py`](../bench/behind.py).

## Where 7-Zip or zstd is better

7-Zip Ultra is 7-Zip at its strongest (`-mx9`), zstd runs at its default.

<!-- evidence: measured -->
Measured with Furl 1.6.0 on a PC with 12 cores.
<!-- end -->

<!-- evidence: behind -->
| | Fast | Balanced | Maximum | Ultra |
|---|---:|---:|---:|---:|
| Larger than with 7-Zip Ultra: public sets |  | 6 of 14 | 1 of 14 | 0 of 14 |
| ... folders with a single kind of files |  | 115 of 339 | 60 of 339 | 11 of 339 |
| ... by more than 5 % |  | 57 of 339 | 6 of 339 | 2 of 339 |
| Larger than with zstd: folders with a single kind of files | 41 of 339 | 11 of 339 |  |  |
| Longer than zstd to pack: public sets | 2 of 14 | 11 of 14 |  |  |
| ... to unpack | 0 of 14 | 4 of 14 |  |  |
<!-- end -->

### Larger archives than 7-Zip's

In the order in which it is worked on. A *folder* has a megabyte or two of a single kind of files; "(2)" is another one with the same kind.

<!-- evidence: larger -->
| What | Balanced | Maximum | Ultra | Plan |
|---|---|---|---|---|
| **Many programs in one folder or file** | vlc-3.0.21 +14.7 %<br>another compiled project +1.6 %<br>ubuntu-24.04.3.tar +1.0 % |  |  | Libraries have code in common, but a block at Balanced only knows itself. Let blocks copy from each other: 4 to 10 % in a first trial |
| **A few megabytes of programs, databases, fonts and the like** | 47 folders, up to +27.0 % (sqlite-made (2)) | 24 folders, up to +6.6 % (coff-objects) | 2 folders, up to +0.2 % (elf-objects (2)) | Balanced takes its quickest search here, although nobody would notice a better one in so little data. Maximum is level with 7-Zip for most of them |
| **Programs for ARM, RISC-V and WebAssembly** | 9 folders, up to +38.2 % (so-riscv) | 5 folders, up to +7.0 % (webassembly) | 1 folder, +0.5 % (so-riscv) | ARM64 gets 5 to 7 % smaller [with 1.6](RESEARCH.md#calls-in-programs-for-arm64-27-december). Then the calls of RISC-V and WebAssembly, and the row above goes for these as well |
| **Old Office files** | 2 folders, up to +9.8 % (word-old) | 2 folders, up to +23.4 % (word-old) | 1 folder, +21.8 % (word-old) | Maximum makes some of them larger than Balanced does. Find out why, then look at their parts of 512 bytes |
| **Source code in one TAR file** | linux-6.12.tar +13.1 %<br>Python as one TAR file +9.7 % |  |  | What its files have in common lies megabytes apart. Something has to find that and spend less than 40 ns on a byte for everything ([tried so far](RESEARCH.md#what-was-still-missing-with-14)) |
| **Large single texts** | enwik8 +5.1 % |  |  | Balanced sorts 2 MB at a time, 7-Zip sees everything. Larger sorts where a file has enough of them for all threads |
| **Games** | freedoom-0.13.0 +3.1 %<br>11 folders, up to +12.1 % (dds (2)) | 3 folders, up to +1.0 % (game-levels) | 1 folder, +0.2 % (bik) | Textures: 13 to 25 % smaller at Maximum, 8 to 17 % at Ultra. That works and comes after 1.6. Then pictures and levels in formats of their own |
| **Packed already** | 14 folders, up to +7.3 % (msi (2)) | 5 folders, up to +1.6 % (jpeg-2000) | 5 folders, up to +1.6 % (jpeg-2000) | GIF files get 23 to 38 % smaller [with 1.6](RESEARCH.md#pictures-in-gif-files-28-december), as they are opened, and so is base64. Installers and CAB files: open what is DEFLATE in there. The rest is a tie, as nobody gets anything out of it |
| **Video without compression** | 3 folders, up to +66.0 % (raw-video) | 1 folder, +12.7 % (raw-video) | 1 folder, +12.2 % (raw-video) | Most of a picture stands in the one before it, which is often farther away than a block at Balanced sees. Then its three planes, brightness and two colours, each as a picture of its own |
| **Numbers written as text** | stanford-dragon +3.8 %<br>3 folders, up to +5.4 % (csv) | stanford-dragon +2.5 %<br>2 folders, up to +4.9 % (csv) |  | Points, prices and measurements in letters: column by column, as [tables of binary numbers](RESEARCH.md#tables-of-numbers) go already |
| **Compiled translations and dictionaries** | 5 folders, up to +39.3 % (translations-qm) | 3 folders, up to +3.5 % (translations-mo (2)) |  | `.qm` files are full of text in UTF-16 whose high byte comes first, which Furl does not take for text |
| **Small folders of text** | 14 folders, up to +7.3 % (logs (2)) | 12 folders, up to +5.0 % (logs (2)) |  | 1.6 packs little text in every way at the same time and takes the shortest, [up to 6 % smaller](RESEARCH.md#little-text-goes-all-ways-28-december). Measure again, then see what is left |
| **Bits that do not begin at a byte** | 2 folders, up to +42.4 % (llvm-bitcode (2)) |  |  | What compilers pass on to each other. Rare, but the libraries that come with Rust have it inside |
| **Science and maps** | 2 folders, up to +8.4 % (parquet) | 1 folder, +0.6 % (genomes) |  | [Parquet](RESEARCH.md#eleven-more-kinds-of-files-28-december): find out what Maximum does better. Genomes: contexts of twelve letters and more |
| **Sound and pictures** | 3 folders, up to +1.8 % (ppm) | 2 folders, up to +0.8 % (bmp) |  | Tiny differences in small files |
<!-- end -->

<details>
<summary>Every one of these folders by itself</summary>

Percent more (+) or less (−) than 7-Zip, at Balanced / Maximum / Ultra; "?" is not measured yet. [All folders](BENCHMARKS-KINDS.md), also those where Furl is ahead.

<!-- evidence: larger-each -->
- **A few megabytes of programs, databases, fonts and the like:** sqlite-made (2) +27.0 / −4.0 / −29.7, maps-shapes (2) +21.9 / −0.1 / +0.1, resources (2) +21.5 / −0.2 / −16.8, so-x86 (2) +19.1 / −3.0 / −12.3, signatures +17.0 / +0.3 / −2.0, locale-tables (2) +14.7 / −3.8 / −14.5, coff-objects +13.1 / +6.6 / −13.3, locale-tables +13.0 / −0.1 / −16.1, coff-objects (2) +12.6 / +5.1 / −17.2, debug-symbols +12.4 / +0.2 / −11.1, ttf (2) +12.3 / +0.7 / −7.8, rust-libraries (2) +11.6 / +0.1 / −7.9, java-modules +11.1 / +2.4 / −15.9, static-libraries +10.4 / +0.2 / −13.2, type-libraries (2) +9.2 / +0.4 / −16.7, sqlite +9.1 / −2.4 / −37.0, ttf +9.1 / +0.8 / −6.3, type-libraries +8.9 / −0.5 / −14.8, language-models (2) +8.8 / −2.7 / −10.6, signatures (2) +8.4 / +0.6 / −4.8, otf +8.4 / +0.3 / −8.8, roms +8.1 / +3.4 / −6.0, sqlite-made +8.0 / −1.0 / −23.0, static-libraries (2) +7.9 / −1.8 / −31.9, dll-dotnet (2) +7.8 / −0.5 / −21.8, android-dex +7.5 / +3.5 / −27.5, dll-dotnet +6.2 / −0.5 / −15.8, debug-symbols (2) +5.9 / −0.3 / −6.9, elf-objects (2) +5.5 / +5.5 / +0.2, node-extensions +5.1 / −17.6 / −22.5, rust-libraries +4.5 / −1.1 / −16.7, dat-of-any-kind +4.0 / −3.8 / −19.2, ttc +3.3 / +0.1 / −6.9, java-classes +2.7 / +2.4 / −18.4, java-classes (2) +2.7 / +2.2 / −23.1, otf (2) +2.6 / −0.2 / −12.3, android-dex (2) +2.5 / +2.2 / −11.1, dylib +2.3 / −4.1 / −14.1, resources +2.2 / +2.1 / −19.2, so-x64 +2.2 / −9.9 / −23.5, exe (2) +2.1 / −13.8 / −20.5, python-bytecode (2) +1.9 / +1.4 / −23.2, roms (2) +1.2 / +0.2 / −0.4, time-zones +0.8 / +0.4 / −26.5, bitmap-fonts (2) +0.7 / +0.3 / −9.3, node-extensions (2) +0.6 / −9.4 / −19.3, so-x86 +0.2 / −7.2 / −19.9.
- **Programs for ARM, RISC-V and WebAssembly:** so-riscv +38.2 / −0.2 / +0.5, webassembly (2) +18.1 / +1.6 / −16.5, webassembly +17.2 / +7.0 / −7.3, so-arm32 (2) +16.4 / −1.0 / −5.9, so-arm64 (2) +15.8 / +0.5 / −10.3, dll-arm64 +15.5 / +1.3 / −11.8, so-arm64 +12.2 / +0.3 / −14.8, so-riscv (2) +5.0 / −2.7 / −16.9, dll-arm64 (2) +1.8 / −5.9 / −17.2.
- **Old Office files:** word-old +9.8 / +23.4 / +21.8, word-old (2) +6.6 / +2.8 / −15.1.
- **Games:** dds (2) +12.1 / +0.5 / −7.6, game-levels +9.3 / +1.0 / −11.7, unreal-maps +8.9 / −1.1 / −7.4, unity-assets (2) +7.4 / −0.7 / −19.6, game-levels (2) +6.2 / +1.0 / −11.2, bik +4.8 / same / +0.2, unreal-assets +3.9 / −2.5 / −4.8, bik (2) +2.0 / −0.4 / −0.3, pcx-sgi +1.9 / −1.1 / −14.5, trackmania +1.7 / −3.3 / −3.9, unreal-maps (2) +0.4 / −4.6 / −7.6.
- **Packed already:** msi (2) +7.3 / same / same, tiff +3.1 / same / −11.4, jpeg-2000 +1.6 / +1.6 / +1.6, cab +1.2 / same / same, spreadsheets (2) +1.1 / −82.0 / −83.5, flac (2) +1.0 / +1.0 / +1.0, avi (2) +0.9 / −3.1 / −3.1, blender (2) +0.9 / +0.9 / +0.9, blender +0.8 / +0.7 / +0.7, avi +0.8 / −1.3 / −1.3, disk-images +0.5 / −0.4 / −1.0, webp +0.4 / −0.1 / −0.1, help-files +0.1 / same / same, cab (2) same / +0.1 / +0.1, ogg (2) +0.1 / −0.3 / −0.3.
- **Video without compression:** raw-video +66.0 / +12.7 / +12.2, raw-video (2) +8.9 / −13.7 / −13.9, edited-video +3.4 / −20.2 / −20.5.
- **Numbers written as text:** csv +5.4 / +4.9 / −8.4, postscript +0.5 / same / −25.4, meshes +0.3 / +0.3 / −3.9.
- **Compiled translations and dictionaries:** translations-qm +39.3 / −0.1 / −15.9, translations-qm (2) +26.3 / +1.8 / −1.4, translations-mo (2) +9.9 / +3.5 / −9.7, translations-mo +6.5 / −0.6 / −9.9, dictionaries +6.3 / +2.0 / −25.7.
- **Small folders of text:** logs (2) +7.3 / +5.0 / −33.0, toml-lock (2) +3.1 / +3.1 / −12.0, gpu-code (2) +2.1 / +1.8 / −19.1, assembler +2.0 / +1.6 / −22.9, tcl-lua (2) +1.4 / +0.9 / −15.8, csharp (2) +0.7 / +0.3 / −17.7, templates (2) +0.6 / +0.3 / −13.1, templates +0.6 / +0.3 / −15.0, qml +0.5 / +0.5 / −18.2, text-old-encodings (2) +0.5 / +0.5 / −22.8, build-files (2) +0.4 / +0.1 / −21.3, ini-inf (2) +0.2 / −0.1 / −18.3, interface-lists (2) +0.2 / +0.2 / −16.6, kotlin-swift (2) +0.1 / −0.2 / −15.1.
- **Bits that do not begin at a byte:** llvm-bitcode (2) +42.4 / −1.3 / −5.2, llvm-bitcode +7.6 / −0.9 / −9.3.
- **Science and maps:** parquet +8.4 / −4.2 / −9.4, genomes +2.3 / +0.6 / −13.7.
- **Sound and pictures:** ppm +1.8 / −1.2 / −15.0, bmp +0.8 / +0.8 / −11.2, midi-tracker (2) +0.4 / +0.3 / −18.4.
- **Fast, larger than with zstd:** certificates +42.2, llvm-bitcode (2) +33.5, translations-qm +24.8, signatures +18.8, translations-qm (2) +12.6, raw-video +11.5, word-old +9.9, msi (2) +7.5, sqlite-made (2) +6.3, so-riscv +5.9, so-arm32 (2) +5.9, signatures (2) +5.8, maps-shapes (2) +5.4, rtf +4.7, otf +4.5, resources (2) +4.0, so-x86 (2) +3.3, ttf +2.8, jar +2.2, trackmania +2.0, trackmania (2) +1.7, dictionaries (2) +1.3, unreal-maps +1.3, cab +1.2, parquet +1.2, llvm-bitcode +0.8, java-modules (2) +0.7, webp +0.7, jar (2) +0.7, edited-video (2) +0.6, help-files (2) +0.4, webassembly +0.3, msix (2) +0.3, help-files +0.2, woff +0.2, office-xml (2) +0.2, woff (2) +0.2, jpeg-2000 (2) +0.2, nupkg-whl +0.1, neural-onnx (2) +0.1, roms (2) +0.1.
<!-- end -->

</details>

### Longer than zstd

How many times as long as zstd, to pack / to unpack. Bold is where Furl is slower.

<!-- evidence: slower -->
| What | Fast | Balanced | Plan |
|---|---|---|---|
| **Files that are opened** |  | kodak **6.7** / **2.4**<br>govdocs1-001 **2.2** / 0.71<br>packages **1.40** / 0.61<br>166 kinds in one folder **1.26** / 0.37<br>173 kinds in one folder **1.22** / 0.37<br>other packages **1.11** / 0.44 | Up to 16 MB are opened whatever else there is to do. A limit that knows how long the rest takes |
| **Tables as text** | covertype **2.5** / 0.39 | covertype **2.9** / 0.67<br>stanford-dragon **2.2** / 0.92 | Fast takes a gigabyte of memory for the 75 MB of `covertype`, and 0.1 for 100 MB of other text. Find out what for |
| **Single large files** | sounds and photographs as one TAR file 0.87 / **1.15**<br>minilm.safetensors **1.09** / 0.46 | minilm.safetensors **2.6** / **1.82**<br>linux-6.12.tar **1.72** / 0.93<br>ubuntu-24.04.3.tar **1.44** / **1.05**<br>freedoom-0.13.0 **1.43** / **1.05**<br>Python as one TAR file **1.35** / 1.01<br>sounds and photographs as one TAR file 0.99 / **1.19**<br>silesia.tar **1.12** / 0.83<br>enwik8 **1.11** / 0.89<br>Windows programs as one TAR file **1.05** / 0.92 | zstd needs a sixth to a ninth of the processor time. Quicker sorts, more to do for threads that wait |
| **Folders** |  | another compiled project **1.67** / 0.51<br>a compiled project **1.42** / 0.38<br>nsynth-test **1.29** / 0.50<br>Python as a folder **1.08** / 0.50<br>Windows programs **1.06** / 0.92<br>vlc-3.0.21 **1.04** / 0.53 | 1.6 finds out much sooner who has packed the icons in programs: [that took half of the time for VLC](RESEARCH.md#files-that-are-packed-already). Trials that do not win have to be given up sooner, above all in compiled projects |
<!-- end -->

**With one thread and with four,** for every program. Furl does four to nine times as much with a byte as zstd, so only quicker code for the same archive helps here: undoing the sort, the coder behind it, the search.

<!-- evidence: few-threads -->
| | Fast, 1 thread | Fast, 4 threads | Balanced, 1 thread | Balanced, 4 threads |
|---|---:|---:|---:|---:|
| enwik8 | **1.30** / **2.6** | **1.21** / 0.78 | **3.8** / **9.3** | **3.3** / **2.6** |
| vlc-3.0.21 | **2.7** / **1.90** | **1.56** / 0.66 | **5.8** / **3.6** | **3.3** / **1.12** |
| ubuntu-24.04.3.tar | **2.6** / **4.3** | **2.1** / **1.30** | **5.3** / **9.0** | **4.1** / **2.6** |
| covertype | **6.8** / 1.00 | **3.4** / 0.41 | **9.4** / **5.8** | **4.6** / **1.71** |
<!-- end -->

## What each level is to reach

**Today.** The first number is the mean over the 14 [public sets](BENCHMARKS-PUBLIC.md), the second one over seven [sets of our own](BENCHMARKS.md#was-furl-made-to-fit-its-benchmarks) that nothing was chosen with. Every set counts the same.

<!-- evidence: standing -->
| | Size against 7-Zip Ultra | Size against zstd | Time, zstd = 1:<br>to pack, to unpack | Times as quick as 7-Zip Ultra:<br>to pack, to unpack | Memory in MB:<br>to pack, to unpack |
|---|---:|---:|---:|---:|---:|
| **Fast** `-1` | +9.0 % · +6.4 % | −21.4 % · −15.2 % | 0.64 · 0.50<br>0.49 · 0.44 | 94 · 74<br>8 · 6 | 241 · 402<br>179 · 285 |
| **Balanced** `-2` | −6.6 % · −5.5 % | −32.6 % · −24.7 % | 1.38 · 1.03<br>0.84 · 0.47 | 43 · 36<br>4 · 6 | 388 · 566<br>237 · 404 |
| **Maximum** `-3` | −16.2 % · −17.1 % | −39.6 % · −34.0 % | 3.86 · 3.65<br>1.17 · 0.83 | 15 · 10<br>3 · 3 | 602 · 703<br>320 · 518 |
| **Ultra** `-4` | −26.9 % · −22.0 % | −47.3 % · −37.8 % | 5.89 · 6.23<br>3.38 · 2.07 | 10 · 6<br>1 · 1 | 480 · 704<br>248 · 422 |
<!-- end -->

**Next.** The last aims are from 26 December 2026.

<!-- evidence: aims -->
| Level | What has become of the last aims | Next aim | What to protect |
|---|---|---|---|
| **Fast** `-1` | It has kept its lead, and 1.6 makes mixed data another 6 % smaller | Quicker than zstd both ways on all 14 public sets (now 12), smaller for all 339 kinds of files (now 298) | Beat default zstd on size and both times. Keep expensive probes out |
| **Balanced** `-2` | 3 to 5 % smaller archives: only for mixed data (6 %), 1 to 2 % for source code and programs. 25 to 40 % less memory: a tenth to a quarter | Smaller than 7-Zip Ultra on 11 of 14 public sets (now 8) and for 270 of 339 kinds (now 224). At most 1.2 times the time of zstd to pack, in the mean with 12 cores (now 1.38) | Beat 7-Zip `-mx9` on size and match or beat default zstd on both times, for as many kinds of files as possible |
| **Maximum** `-3` | 8 to 12 % smaller archives: 8 % for mixed data, 1 to 3 % for the rest. 30 to 50 % less memory: reached | 20 % smaller than 7-Zip Ultra in the mean (now 16.2 %), larger on none of the public sets (now 1). Unpacks as quickly as zstd in the mean (now 1.17 times its time) | Extend the size lead over 7-Zip and keep packing many times as fast. Unpacking stays quick: whoever gets the archive has not chosen the level |
| **Ultra** `-4` | New with 1.6: source code 10 to 12 % smaller than at Maximum, programs 5 to 9 % | Silesia in 34.4 MB, a quarter more than PAQ8px (now 36.1, 31 % more), and smaller than ZPAQ at its strongest on every public set (now 6 of 9). Whatever is not made of small files unpacks at 100 MB/s (now 98 at least) | The same bytes on every processor. Unpacking in a time that people accept, and nobody gets it without having asked for it |
<!-- end -->

## Ultra

Ultra (`-4`) is for those who want the smallest archive and take the time for it, also when it is unpacked: whoever does that has to do all the work once more. It comes with 1.6, as an opt-in, and is never the default.

**What it does today.** All that Maximum does, and three things more. It [foretells text letter by letter](RESEARCH.md#mixing-contexts-for-text) from twelve things that stand before it, [programs and tables bit by bit](RESEARCH.md#programs-and-records-bit-by-bit), and
takes [more care behind the sort](RESEARCH.md#a-coder-that-weighs-27-december). Every block goes the way that makes it smallest.

**What it brings and what it costs** ([more numbers](RESEARCH.md#the-branch-against-156-29-december)).

<!-- evidence: ultra -->
12 cores, size in MB, seconds to pack / to unpack:

| | Ultra | Maximum | 7-Zip Ultra | Time: Ultra | Maximum | 7-Zip Ultra |
|---|---:|---:|---:|---:|---:|---:|
| Silesia, one file of 212 MB | 36.1 | 39.0 | 48.7 | 2.1 / 1.3 | 1.0 / 0.3 | 54 / 1.6 |
| Python, a folder of 101 MB | 15.0 | 17.1 | 20.0 | 1.4 / 1.3 | 0.9 / 1.1 | 24 / 4.0 |
| Windows programs, 72 MB | 16.6 | 17.4 | 20.5 | 0.9 / 0.7 | 0.4 / 0.1 | 16 / 0.7 |
| Packages, 260 MB | 98.2 | 108.5 | 228.3 | 9.8 / 5.5 | 5.9 / 2.0 | 23 / 3.1 |

The 339 folders with a single kind of files, in the mean: −19.9 % against 7-Zip Ultra, −12.3 % against Maximum.
<!-- end -->

With fewer cores it takes longer: on one thread, source code takes four to six times as long to unpack as at Maximum. Photographs, sound and what cannot be opened are as large as at Maximum.

**How far it is from the best that is known.** These programs only want the smallest result. Theirs are published numbers from other PCs, for [Silesia](http://mattmahoney.net/dc/silesia.html), a mixture of 212 MB, and for [enwik8](http://mattmahoney.net/dc/text.html), 100 MB of Wikipedia.

<!-- evidence: smallest -->
| | Silesia, MB | enwik8, MB | A gigabyte takes, to pack / to unpack |
|---|---:|---:|---:|
| PAQ8px (v218; v206 for enwik8) | 27.5 | 15.8 | 81 / 82 hours |
| cmix v21 | 28.3 | 14.6 | 173 / 177 hours |
| ZPAQ at its strongest | 39.0 | 17.9 | 1.9 / 4.1 hours |
| **Furl Ultra** | **36.1** | **24.5** | 10 / 6 seconds |
| 7-Zip Ultra | 48.7 | 24.8 | 256 / 8 seconds |
<!-- end -->

Some programs get further with Silesia (25.5 MB and less), because they know something about just these twelve files. That helps nobody with files of their own.

**What could still come:** textures of games, prices and MP3 files, [see below](#what-comes-next). Then what the comparison with PAQ8px shows, file by file: it has not been made yet. Books and other prose are the first suspect, as Ultra still sorts them. And whatever is ahead at Ultra in [the list above](#where-7-zip-or-zstd-is-better).

## Taken over

| Since | What | What it brings |
|---|---|---|
| 1.6 | [Tables of numbers](RESEARCH.md#tables-of-numbers), column by column | GPS tracks, prices, star catalogues: half and less. All levels |
| | [Letters that stand for bytes](RESEARCH.md#bytes-that-stand-as-letters-28-december) (base64) become bytes again | A mailbox with attachments 19 to 37 % smaller, SVG drawings 12 to 18 %. From Balanced on |
| | [Pictures in GIF files](RESEARCH.md#pictures-in-gif-files-28-december) are opened | 23, 31 and 38 % smaller at Balanced, Maximum and Ultra |
| | [Calls in programs for ARM64](RESEARCH.md#calls-in-programs-for-arm64-27-december) say whom they call | 5 to 6.6 % smaller. All levels |
| | [Models that count](RESEARCH.md#models-that-count-27-december-version-5-of-the-format) what they have seen | Up to 2.7 % for folders of small files, 0.4 to 0.9 % for most others |
| | [Pictures in PNG files](RESEARCH.md#line-filters-of-png-pictures) without the filters of their lines | 6 to 8 % smaller at Maximum |
| | [Little text goes all ways](RESEARCH.md#little-text-goes-all-ways-28-december) at the same time | Up to 6 % smaller, up to 20 % quicker, never larger |
| | [Less memory](RESEARCH.md#less-memory-27-december) | A quarter to a half less to pack at Maximum, up to a third less at Balanced |
| | [Threads have something to do](RESEARCH.md#where-balanced-lost-its-time-28-december), and [no large pages](RESEARCH.md#what-the-system-takes-27-december) | 4 to 11 % less time to pack at Balanced; up to a third less where Windows has hardly any memory free |
| | Ultra | See above |
| 1.5.7 | Damaged archives | Everything that the damage has not reached can be extracted |

## Tried and left out

So that nobody tries it again without a new idea. The links lead to the numbers.

| What | Why not |
|---|---|
| [LZ and the text mixer in one block](RESEARCH.md#mixing-contexts-for-text) | 2.8 to 3.6 % of the mixed text at most, before positions and lengths are paid for |
| [A lighter mixer](RESEARCH.md#mixing-contexts-for-text) for few cores, or one that asks less | It still takes twice as long as without; asking less brings 0.1 to 0.3 % |
| [Typical text in front of every block](RESEARCH.md#mixing-contexts-for-text) | 4 to 6 % for 200 KB, below 1 % from a megabyte on, and every program gets 16 KB larger |
| [The coder that weighs](RESEARCH.md#mixing-contexts-for-text) at Maximum | 1.3 to 4.4 % smaller, but two to four times as long to unpack |
| [Text with filled lines](RESEARCH.md#a-coder-that-weighs-27-december) | 2.5 to 3 % for books, 0.5 to 1 % for documentation |
| [Better choices](RESEARCH.md#tables-of-numbers) between the methods | Perfect ones would save 0.04 % at Balanced and 0.27 % at Maximum, nearly all of it in tables, which are recognised now |
| [Another order](RESEARCH.md#tables-of-numbers) of the files in a TAR | Less than 1 % |
| [Streams of DEFLATE that come twice](RESEARCH.md#tables-of-numbers) | 5 % of one set of packages, 0.4 % of the other |
| [Calls in programs for 32-bit ARM](RESEARCH.md#calls-in-programs-for-arm64-27-december) | 0.2 % larger, and 1 % smaller for the short instructions |
| [Letting earlier bytes go sooner](RESEARCH.md#less-memory-27-december) while unpacking | 62 of 1,517 MB |
| [The graphics card](RESEARCH.md#the-graphics-card) for anything but undoing the sort | The other models learn after every symbol, so nothing can go side by side |

## What comes next

In this order: first where others are ahead today, then by how much people have of it, what it saves and what it costs. [Why, and where the numbers come from](RESEARCH.md#what-comes-next-and-why-29-december).

1. **Programs at Balanced.** Libraries that have code in common see each other, and a few megabytes get a better search. First trials: 4 to 10 % smaller, single kinds up to 26 %.
2. **Old Word files at Maximum.** Find out why they come out larger than at Balanced.
3. **Source code in one TAR file and large texts at Balanced.** The same cheap search for repeats far away. An earlier trial of it beat sorting for Go, but not for Python.
4. **Photographs at Balanced,** about 15 % smaller, if a simple coder turns out to be quick enough. 7-Zip and zstd get 2 to 3 % out of them.
5. **Textures of games, and prices.** 13 to 25 % smaller. It works; times and tests are missing.
6. **Files that are packed already, at Balanced.** Open more of them in the same time.
7. **Pictures without losses:** PNG, BMP, TIFF, camera RAW, and video that nobody has packed.
8. **Numbers written as text:** tables, SQL, 3D models, column by column. First trials go from 24 % smaller to 59 % larger, so every file has to be asked.
9. **More packed files that nobody opens:** CAB and MSI, fax pictures in PDF, layers in PSD, Snappy in Parquet. And Java classes.
10. **MP3 at Maximum and Ultra.** Another program makes them 16 % smaller.

1 to 3 need no new format. 4 and 5 are the first ones for version 6.

**Also open, for whenever it fits:**

| Idea | First comparison | Reason to stop |
|---|---|---|
| **The programs' predictor for text** at Ultra | JavaScript and CSS 3.1 % smaller, XML 1.6, HTML 1.3. In general the text mixer is 2 to 4 % ahead, and only a trial of both tells | The trial takes longer than 1 % is worth |
| **Single texts of 5 to 50 MB** at Balanced | 1.3 to 3 times the time of zstd, for archives that are a third to a half smaller | A fifth of a second at most, and there is nothing to be had without giving up size |
| **Letters inside of something packed** | Base64 in a ZIP file or an Office document stays as it is. Needs a second list of notes in the index | Fewer than one set in a hundred has any |
| **Large mailboxes** at Balanced | Letters are only opened up to 16 MB and an eighth of the files. A mailbox of a gigabyte is all letters | Time to pack, against zstd |
| **Parquet and genomes** | [What Maximum does better](RESEARCH.md#eleven-more-kinds-of-files-28-december), and whether Balanced can afford it. Contexts of twelve letters and more | The gain at Balanced stays below 5 % |
| **Matches in what is nearly noise** | Floating point numbers get 0.3 to 0.6 % smaller without any match. Prices from what literals really cost would say so | It costs time for everything else |
| **Small files about the same thing** in other formats | [Genomes and maps](RESEARCH.md#eleven-more-kinds-of-files-28-december): 7-Zip makes more of what four files have in common | Below 3 % for folders of small files, or other sets get larger |

## How to judge a trial

1. Change one thing. Choose with the `tune` sets of [`bench/sets.json`](../bench/sets.json), confirm with those that nothing was chosen with, once the choice is made.
2. [Measure](DEVELOPMENT.md#measuring) size, both times and the peaks of memory for **each** set, the old and the new build in turns. A win on one set cannot hide a loss on another. What lies within the noise is not decided yet.
3. Unpack to disk and compare every byte, also in archives with several groups, with versions, and in damaged ones. The same input makes the same archive, whatever the number of threads.
4. Write the decision into [RESEARCH.md](RESEARCH.md) with its numbers, also if the idea was left out, and bring this page up to date.
