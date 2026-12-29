# How Furl works

Furl packs files and folders into one single file, an **archive**, and gets them out again. This page explains what happens on the way: why the archive is
small, why it does not take long, how Furl makes sure that nothing is lost, and what all of that costs.

Every part begins with a simple explanation. *In more detail* is for those who want to know more; leave it closed, and you still get the whole picture. Only
one question? [Is anything lost?](#is-anything-lost) [Where is the catch?](#where-is-the-catch) [How can I check it myself?](#check-it-yourself)

## In short

Most files say the same things many times over. Furl finds what repeats, anywhere in the archive, and stores it once. For the rest it picks a method that
suits the data: one for text, others for programs, sound and photographs. Files that are packed already, such as ZIP files, are opened, packed better, and
later made again exactly as they were. All parts of the processor work at the same time, so it does not take long.

Nothing is left out to save room: what you unpack is what you packed, and Furl checks that every time. The price is mostly memory. Furl needs much more of it
than simpler programs.

## From a folder to an archive

```mermaid
%%{init: {"flowchart": {"nodeSpacing": 20, "rankSpacing": 30}}}%%
flowchart TD
    files["Files and folders"] --> sort["Sort by type"]
    sort --> unwrap["Open what is<br/>packed already"]
    unwrap --> once["Store repeats once"]
    once --> look["Look, then choose"]
    look --> text["Text"]
    look --> code["Programs"]
    look --> sound["Sound,<br/>pictures"]
    look --> full["Hardly<br/>shrinks"]
    text --> blocks["Pack in blocks"]
    code --> blocks
    sound --> blocks
    full --> blocks
    blocks --> check["Check"]
    check --> archive["Archive"]
```

1. **Sort.** Files of the same type go next to each other. The more two neighbours are alike, the less room they need together.
2. **Open what is packed already.** A ZIP file, a Word document or a PNG picture hardly gets smaller as it is. So Furl takes out what is inside and goes on
   with that.
3. **Store repeats once.** The same photograph lies in two folders, or an old version of a program beside the new one. Furl stores what they share only once,
   and in the other place a short note: the same as over there. How far apart they are does not matter.
4. **Look, then choose.** Furl looks at the data itself, not at the name of the file. If it is not clear which method is best, it tries several on a small
   **sample** and takes the winner.
5. **Pack in blocks.** The work is cut into **blocks**, which all cores of the processor share. (A **core** works by itself; many processors have 4 to 16.) The
   archive comes out the same, whether one core has made it or sixteen.
6. **Check.** Every block and every file gets a **checksum**, a number worked out from all of its bytes. (A **byte** is the smallest part of a file, in plain
   English text one letter.) If one byte changes later, the number does not fit any more. At the end Furl reads the archive's table of contents once more, and
   only then gives the archive its name.

<details>
<summary><b>In more detail</b></summary>

- **Sort.** Files are ordered by their extension, then by folder and name. Their contents, one after the other, are one long stream. It is cut into groups of
  up to 256 MB. While one group is being packed, the next one is already being read.
- **Repeats.** In a group Furl looks at about one place in 64, chosen by the bytes that stand there, so equal contents are looked at in equal places. What
  repeats too far away for the methods below to see it is taken out here, from 512 bytes on. If an archive takes several groups, Furl cuts all contents into
  pieces of about 1 KB instead, again at places that depend on the contents alone, and remembers a fingerprint of 128 bits for each. So it recognises what
  came gigabytes ago without having kept it in memory. That two different pieces have the same fingerprint is as good as impossible, and the checksum of the
  file would show it. A copy always refers to the first place that has the contents, so nobody has to follow chains of copies to take out a single file.
- **Look.** Every 64 KB get a first look: how often does each of the 256 possible bytes occur? Text uses few of them; in what is packed already all are about
  equally frequent. Programs are recognised by their headers and their instructions. If there is much data, Fast and Balanced only look at an eighth of it.
- **Choose.** A sample has 128 KB, for text at Maximum 512 KB from 16 places. It is packed in two or three ways, and the smallest result wins. What gets less
  than 2 % smaller in all of them is stored as it is or goes the quickest way.
- **Blocks.** They hold about 1 MB at Fast, 1 to 8 MB at Balanced, and up to 16 MB at Maximum. Large ones make a smaller archive, small ones give more cores
  something to do.
- **The same archive every time.** No decision depends on how many cores there are or how quick they are. Tests pack the same files with 1, 2, 5, 32 and 100
  threads and compare what comes out.

In the source: [`writer.rs`](../crates/furl-engine/src/archive/writer.rs), [`earlier.rs`](../crates/furl-engine/src/archive/earlier.rs),
[`repeats.rs`](../crates/furl-engine/src/archive/repeats.rs), [`classify.rs`](../crates/furl-engine/src/archive/classify.rs).

</details>

## The three levels

You choose how much time Furl may take.

| | Fast (`-1`) | Balanced (`-2`) | Maximum (`-3`) |
|---|---|---|---|
| Good for | when time counts | nearly everything, the default | what you keep or send |
| Spends its time on | one quick search for repeats | sorting text, a quick search in the rest | long searches, large blocks, trying several methods |
| Files that are packed already | stay closed | opened where it pays | opened wherever possible |
| JPEG photographs | hardly smaller | hardly smaller | about a fifth smaller |
| 101 MB of source code | 22.6 MB in 0.16 s | 18.1 MB in 0.64 s | 17.5 MB in 0.99 s |
| A folder of 5.9 GB | 1,210 MB in 3.0 s | 785 MB in 12.0 s | 764 MB in 22.3 s |

Measured with version 1.5.6 on a PC with 12 cores. Two well-known programs for comparison: zstd, made for speed, turns the source code (the text that
programmers write) into 26.5 MB in 0.59 s. 7-Zip, made for small archives, needs 22.0 s at its strongest setting and gets to 20.0 MB.
[BENCHMARKS.md](BENCHMARKS.md) has all numbers.

With thousands of small files, most of the time goes into opening them. Balanced uses that time to pack them nearly as thoroughly as Maximum.

<details>
<summary><b>In more detail</b></summary>

- **Fast** replaces frequent words, separates the numbers in programs and foretells sound like the other levels (see below). Everything else goes through one
  quick search in blocks of about 1 MB that know nothing of each other.
- **Balanced** usually makes each block in one go, from reading to the finished result, so that everything stays in the fast memory of a core. Text is sorted
  in blocks of 2 MB. It goes a more thorough way, with text blocks of 8 MB and longer searches, for folders of small files (48 KB or less on average), for
  folders of more than about 300 MB whose files have 2 MB or less on average, and usually for text if there is no more than 64 MB of it.
- **Maximum** sorts text in blocks of up to 16 MB, tries sorting and searching for every piece of it, searches the whole group for repeats, and is the only
  level that has a method for photographs.
- `-0` only puts files together and adds checksums.

An archive says of every block how it was made. Whoever unpacks it need not know the level.

In the source: [`direct.rs`](../crates/furl-engine/src/archive/direct.rs), [`thorough.rs`](../crates/furl-engine/src/archive/thorough.rs),
[`group.rs`](../crates/furl-engine/src/archive/group.rs).

</details>

## The methods

*Info* in the app and `furl i photos.furl` show how much of an archive went through which of them.

### Short repeats

In "the cat sat on the mat, the cat sat on the hat", the second "the cat sat on the" need not be written out. A note is enough: go back 24 letters and copy
19. ZIP, 7z and zstd do the same. Fast packs nearly everything in this way, the other levels programs and whatever else is full of repeats.

<details>
<summary><b>In more detail</b></summary>

This is LZ77, a method from 1977. Programs that use it differ in how far back they look, how long they search, and how briefly they write down the notes.

- **Fast** writes the notes with Huffman codes, which give frequent things short codes.
- **Balanced and Maximum** estimate before every symbol how likely each possible one is, and spend few bits on what was to be expected. The estimates come from
  several models that learn all the time and are mixed. The coder is range ANS. A model has 16 probabilities, which fit into one register of the processor,
  so all of them are compared or changed in a single step.
- **Maximum**, and Balanced on its thorough way, do not simply take the longest repeat at each place but look for the cheapest way through the whole block.
  An index of the whole group lets a block refer to everything before it. Blocks are unpacked side by side all the same: each restores what it can by itself,
  and what refers to earlier blocks is filled in at the end.

In the source: [`codec/quick`](../crates/furl-engine/src/codec/quick), [`codec/lz`](../crates/furl-engine/src/codec/lz).

</details>

### Text

First, frequent words get short codes. A word such as "because" then takes one or two bytes instead of seven.

Then Furl puts the letters into another order, in which equal ones stand side by side. Take all places in an English text where "he" and a space come next.
The letter before is nearly always a "t", as in "the". So if you sort all places of a text by what comes next, and write down the letter before each of them,
you get long rows of equal letters. Instead of "ttttttttTttttt" it is enough to note: 8 times t, once T, 5 times t. The surprising part is that the original
order can be worked out from the new one, exactly.

<details>
<summary><b>In more detail</b></summary>

- **Words.** Every group has its own list of words, made from what is in there. The most frequent ones get one byte, the others two. Text in UTF-16, as many
  programs for Windows write it, becomes UTF-8 before.
- **Sorting.** This is the Burrows-Wheeler transform from 1994, known from bzip2. Long repeats are taken out first. The result is written down as runs: which
  letter, and how many of it. Both are foretold from what came just before.
- **Sorting or searching?** Source code that repeats itself and files made by programs often get smaller with the search for repeats. Maximum, and Balanced on
  its thorough way, try both on a sample of every piece, and also count what it costs to change from one to the other.
- **Tables.** Data that is no text but full of short patterns is sorted as well, turned back to front, because what stands before a number says more about it
  than what follows.

In the source: [`codec/text`](../crates/furl-engine/src/codec/text), [`codec/bwt`](../crates/furl-engine/src/codec/bwt),
[`runs.rs`](../crates/furl-engine/src/codec/runs.rs).

</details>

### Programs

Programs are full of instructions such as "go on 5,312 bytes further ahead". The instruction is the same every time, but the number is always another one,
and that tears the repeats apart. Furl separates the two: the instructions go one way, the numbers another. Each of them alone is much easier to pack.

<details>
<summary><b>In more detail</b></summary>

This works for 32-bit and 64-bit programs for processors by Intel and AMD, also inside of other files. Furl goes through the machine code instruction by
instruction. The instructions themselves stay where they are. The targets of jumps, addresses and constants go through small models that know which
instruction they belong to. The tables that programs for Windows have about themselves get models of their own. Programs for other processors, .NET and Java
are packed like other data.

In the source: [`codec/exe`](../crates/furl-engine/src/codec/exe).

</details>

### Sound and pictures without compression

A recording is a long row of numbers, and each of them is close to the ones before it. So Furl foretells the next number and only writes down by how much it was
wrong. After 1000, 1004 and 1008 it expects 1012. If 1013 comes, all there is to store is a 1. That works for WAV and AIFF files, for pictures without
compression such as BMP files, and for many measurements.

<details>
<summary><b>In more detail</b></summary>

WAV and AIFF files say themselves how their numbers are stored: with 8 to 32 bits, as whole numbers or floats, in up to eight channels. In other data Furl
looks for such patterns. For sound it works out again after every 256 numbers with which weights the latest 24 would have foretold them best (least squares). A
second, small filter corrects the rest as it goes along (LMS). Pictures only have the second one, which looks at the dots to the left and above. The errors go
through models that know how large the errors nearby were.

In the source: [`sounds.rs`](../crates/furl-engine/src/archive/sounds.rs), [`codec/samples`](../crates/furl-engine/src/codec/samples).

</details>

### Photographs

A JPEG photograph is packed already, and the camera has left out fine detail to make it small. Furl does not touch the picture. It only takes back the
last step of JPEG, a simple code that loses nothing, and writes down the same numbers in a better way. When you unpack, it makes the same JPEG file again, bit for
bit. That saves about a fifth. It takes time, so only Maximum does it.

<details>
<summary><b>In more detail</b></summary>

A JPEG file describes squares of 8 x 8 dots with 64 numbers each, and writes these numbers down with a Huffman code. Furl takes back that code alone. Then it
foretells the numbers of every square from the ones to the left and above. Photographs inside of other files are found as well. If one is nearly the same as
another one before it, it is treated as a repeat, because that saves more. The idea is known from the program Lepton; the code is Furl's own.

While Furl packs a photograph it makes the file again and compares the two. If a single bit is different, the original bytes are stored as they were.

In the source: [`photos.rs`](../crates/furl-engine/src/archive/photos.rs), [`codec/jpeg`](../crates/furl-engine/src/codec/jpeg).

</details>

### Files that are packed already

In a ZIP file nothing repeats any more, because somebody has packed it before. So Furl unpacks it and packs the contents with its own methods. This goes for
everything that is a ZIP file inside (DOCX, XLSX, JAR, APK), and for GZIP, PNG and PDF. If the contents also lie beside such a file, it takes next to no room.

The hard part is to get the very same file back, as the same contents can be packed in many ways. But nearly all of these files were made by a few well-known
programs. Furl does what they would have done, and keeps a short note wherever the original differs.

<details>
<summary><b>In more detail</b></summary>

All these files hold data in the format DEFLATE, and nearly all programs that write it use zlib or one of its descendants. Furl knows 69 combinations of
packer and settings. It tries which one fits, and notes where the file does something else. For most files the notes take a thousandth of the packed size or
less. Furl then makes the packed bytes again and compares them. If they differ, or if the notes take more than a third of the packed size, the original stays
as it is. That happens with packers that try many ways to find the smallest one, such as Zopfli and 7-Zip. The idea is known from the programs precomp and
preflate. The code is Furl's own, but it follows zlib and its descendants step by step, as [THIRD-PARTY-NOTICES.md](../THIRD-PARTY-NOTICES.md) says.

To do the work of another packer again takes long, also when unpacking. Balanced therefore opens the files that give most for it, up to 16 MB of contents
and an eighth of the size of all files. Maximum opens all that it can. Of 260 MB of software packages Balanced makes 220 MB in 0.51 s, Maximum 110 MB in
6.0 s, and 7-Zip at its strongest setting 228 MB in 24 s.

In the source: [`opened.rs`](../crates/furl-engine/src/archive/opened.rs), [`codec/replay`](../crates/furl-engine/src/codec/replay).

</details>

### What stays as it is

MP3 files, videos, RAR and 7z archives and encrypted files hardly get smaller, neither with Furl nor with 7-Zip or zstd. Furl notices that on a sample and
does not waste time on them.

## Unpacking

Everything goes backwards. All cores unpack blocks, repeats are copied to where they belong, and ZIP files and photographs are made again. If you only want
one file, Furl only reads the blocks that this file needs.

<details>
<summary><b>In more detail</b></summary>

- The longest tasks come first, so that all cores are done at about the same time. Files that were packed already come last, because their contents have to be
  there before.
- To bring sorted text back into its order means to jump through the memory. That is more than half of the work for text at Maximum. From about a gigabyte of
  such text on, Furl on Windows lets the graphics card do it, if that has memory of its own and a driver for Vulkan 1.3. Every block from the card is
  checked, and if one is wrong the processor does it again. `--no-card` does without.

In the source: [`read.rs`](../crates/furl-engine/src/archive/read.rs), [`decode.rs`](../crates/furl-engine/src/archive/decode.rs).

</details>

## Is anything lost?

No. Every file comes out byte for byte as it went in, sound and photographs included. Furl makes sure:

- **Checksums.** Every block is checked before it is unpacked, and every file when it is complete. If a number does not fit, Furl says so and does not keep the
  file.
- **A trial while packing.** Photographs and files that were packed already have to be made again. Furl does that once while it packs, and compares. If
  anything differs, it stores the original bytes.

Two things are left to you. Furl does not unpack a new archive by itself to see whether all of it is right: *Test* in the app and `furl t photos.furl` do
that, without writing files. And damage that comes later, from a failing disk for example, is noticed but cannot be repaired. So keep a second copy of
everything that matters.

Furl has also made mistakes, and the [list of changes](../CHANGELOG.md) names them. Version 1.5.0 made some archives at Maximum that only later versions can
open, and before 1.5.5 links to files (symbolic links) were packed as empty files on Windows. Both are corrected.

<details>
<summary><b>In more detail</b></summary>

- With the contents an archive keeps names, the date of the last change, and attributes such as "hidden"; on Linux also who may do what with a file. It does
  not keep owners, access lists or the date when a file was made.
- On Windows, a link counts as what it leads to. Some lead out of the folder that you pack, and then the archive has more in it than that folder. The app shows
  you these and asks; `furl` says so, and leaves them out with `--links-outside skip`. On Linux links go into archives as links.
- If a part of an archive gets damaged later, to extract all of it stops there. Files that do not need that part still come out if you name them, or choose them
  in the app.
- Nothing is left half done. A new archive has another name until it is complete. If you unpack over an older file, that one stays until the new one is
  complete and has been checked.
- Tests pack made-up files of every kind at all levels, unpack them and compare every byte. They change archives, cancel jobs at any moment, and break off
  writing as if the power had failed. They also open archives that released versions have made, from 1.0.0 on.
- A program called fuzzer makes archives that are wrong on purpose, but have the right checksums. With these, Furl must neither crash nor use up all memory,
  nor write outside of the folder that you have chosen.
- Both run on Windows and on Linux for every change on GitHub. They are in [`crates/furl-tests`](../crates/furl-tests), and
  [DEVELOPMENT.md](DEVELOPMENT.md#testing) explains them.
- The checksums have 64 bits, of which 32 are kept for blocks. They find damage that happens by accident. Against somebody who changes an archive on purpose
  only a password helps.

</details>

## Versions of a folder

An archive can keep every state of a folder, like a backup that you make again and again. Furl looks at size and date of the files, reads only those that
have changed, and stores only what is new in them. You can open every version like an archive of its own, and delete old ones to get their room back. If the
PC goes off in the middle, all earlier versions are still there.

<details>
<summary><b>In more detail</b></summary>

- Such an archive grows at its end. Two small pages at its beginning take turns to say what counts. Furl writes everything new first, makes sure that the disk
  has it, and only then writes the page that is not in use. Whatever happens before that, the other page still describes the state before.
- Changed files are compared with their older selves. Pieces of about 64 KB are also known by a fingerprint (SHA-256), so contents are found again if a file
  has moved or has another name.
- From the second version on, new files are read back and checked before the version counts, if they have no more than 2 GB together.

In the source: [`versions.rs`](../crates/furl-engine/src/archive/versions.rs), [`ledger.rs`](../crates/furl-engine/src/archive/ledger.rs),
[`older.rs`](../crates/furl-engine/src/archive/older.rs).

</details>

## Passwords

With a password Furl encrypts everything: the contents, the names of the files and their sizes. It uses AES-256, a widely used standard. There is no second
way in: whoever forgets the password cannot open the archive any more.

An archive has one password for all that is in it, or none. So Furl refuses to add something with a password to a `.furl` archive that has none, instead of storing it openly.

<details>
<summary><b>In more detail</b></summary>

Every block and the table of contents are sealed on their own with AES-256-GCM, the blocks together with their place in the archive, so nobody can change or
swap them unnoticed. The key comes from the password through PBKDF2 with HMAC-SHA-512, 210,000 rounds and random salt. That makes every guess slow, but a short password
can be guessed all the same. The ciphers are not Furl's own: on Windows they are those of the system, on Linux those of the RustCrypto project. Everybody can
still see that it is an archive by Furl, and how large it is.

In the source: [`crypto.rs`](../crates/furl-engine/src/archive/crypto.rs).

</details>

## Where is the catch?

On eight of the nine sets of data in the [benchmarks](BENCHMARKS.md), Balanced makes smaller archives than 7-Zip at its strongest setting, and packs in a time
that is not far from that of zstd at its default: from a quarter less to two fifths more. Four things make that possible:

- **All cores work.** The PC in the benchmarks has 12, and Furl uses them all. zstd at its default uses up to four threads. (A **thread** is one line of work;
  here every core handles two.) Added up over all cores, Furl does more work than zstd, not less.
- **Newer processors** can work on 32 bytes in one step (AVX2: Intel since 2013, AMD since 2015). Furl does not run without that.
- **A method that fits the data** need not search for long. Where there is nothing special about the data, the lead over 7-Zip is small: 2.7 % for eleven
  everyday folders, most of them text.
- **Many files at a time.** For folders zstd needs `tar`, a program that puts all files into one and reads them one by one. Furl reads many side by side. With a
  single large file that advantage is gone: for 212 MB Balanced needs 0.29 s and zstd 0.26 s.

What you pay:

- **Memory.** To pack and unpack the folder of 5.9 GB Balanced took 2.0 and 2.8 GB, Maximum 3.7 and 2.6 GB. zstd needed about 0.1 GB.
- **A busy PC.** Furl keeps all cores busy; `-t 4` limits it to four threads. The fewer cores there are, the less there is of its lead in time: with 8 of
  them zstd packs quicker nearly everywhere ([numbers](BENCHMARKS.md#the-number-of-cores)).
- **A young format.** Version 1.0 came out in December 2026; ZIP and 7z have been in use for decades. Do not expect other programs to open `.furl` files.

Where others are better:

- **Source code in one `tar` file:** Balanced makes it 10 % larger than 7-Zip at its strongest and takes 40 % longer than zstd.
- **Folders with only one kind of text,** above all XML, C headers and HTML: 7-Zip has a method for text, PPMd, that can beat Furl there.
- **Speed above all:** zstd packs single files sooner with `-1`, and some also with all threads (`-T0`), into larger archives. Maximum always takes longer to
  pack than zstd at its default, and often to unpack.
- **Many small files and a virus scanner:** it was off in the benchmarks. The one of Windows holds up programs that nobody has signed, like Furl, so thousands
  of small files can take longer to unpack than with the `tar` of Windows.

## Questions and answers

**Is it another program under a new name?** No. The format, the engine and its methods were written for Furl, first in C++ and since version 1.2 in Rust. The
ideas are not new; many are decades old, and the parts above name them. For `.furl` archives the engine uses nobody else's packer: the
[few packages](../crates/furl-engine/Cargo.toml) that it is built with lead to the system and the graphics card, or encrypt on Linux. 7-Zip's `7z.dll` comes
along unchanged, but like the archive library of the system it is only there for other kinds of archives, such as 7z and RAR.
[THIRD-PARTY-NOTICES.md](../THIRD-PARTY-NOTICES.md) lists everything that comes from others.

**What if Furl disappears one day?** What you have goes on working: `furl.exe` needs no installation and no internet, so keep a copy beside your archives. The
source code, for Windows and Linux, is public under the MIT licence, and anybody may go on with it. [FORMAT.md](FORMAT.md) describes the format; for the last
details it points to the code. Every new version has to open the archives of all earlier ones, and tests see to that. For archives that other programs can
open, choose ZIP, 7z or TAR. Furl makes these as well.

**Can I go on working while Furl packs?** Yes. It uses all that the PC has, so a large job can make other programs stutter. Press *Background* then, or add `--background` on the command line:
everything else gets the processor and the disk first. In a test with a picture to draw 60 times a second, 3 of 100 came too late beside Furl, and none beside Furl in the background. If the PC
has nothing else to do, the job takes no longer that way, unless its files have to be read from an SSD: that can take half as long again.

**Why should I believe the benchmarks?** You need not. They come from the project itself, from one PC and with data that it has chosen. That is why
[BENCHMARKS.md](BENCHMARKS.md) names the conditions, and the cases that Furl loses. Sizes should come out the same on every PC. Times will not: they depend on
processor, disk and virus scanner.

## Check it yourself

Open PowerShell from the Start menu and take a folder that you know, here `D:\Photos`:

```
furl a test.furl D:\Photos          # pack it
furl t test.furl                    # unpack it in memory and compare all checksums
furl x test.furl -o D:\Unpacked     # unpack it to another place, as D:\Unpacked\Photos
```

(The installer can add the command `furl`; where the ZIP file was unpacked it is `.\furl.exe`.) Now compare the two folders. These lines let Windows, and not
Furl, work out a checksum for every file (SHA-256). If they print nothing, all names and contents are the same:

```powershell
function Sums($folder) {
    Get-ChildItem -LiteralPath $folder -Recurse -File -Force | Get-FileHash |
        ForEach-Object { $_.Hash + $_.Path.Substring($folder.Length) }
}
Compare-Object (Sums D:\Photos) (Sums D:\Unpacked\Photos)
```

Write the folders in full, without `\` at the end. On Linux, `diff -r ~/photos ~/unpacked/photos` compares byte by byte.

To repeat the benchmarks you need Windows, Python, 7-Zip, zstd and the source code of Furl:

```
python bench\compare.py --furl path\to\furl.exe --zstd path\to\zstd.exe D:\Photos
```

It packs and unpacks the folder with all three in turns, compares what comes out with the original, and prints sizes, times and memory. More about the
[published numbers](BENCHMARKS.md#how-to-repeat-this) and about [measuring](DEVELOPMENT.md#measuring).

## Words

- **Block:** a part of the data that is packed and checked by itself.
- **Byte:** the smallest part of a file. A KB is a thousand of them, an MB a million, a GB a billion.
- **Checksum:** a number worked out from all bytes of something, to notice when one of them changes.
- **Core:** a part of the processor that works by itself. **Thread:** one line of work in it.

## Where to read on

- [BENCHMARKS.md](BENCHMARKS.md): all numbers, and where Furl does not win
- [FORMAT.md](FORMAT.md): how an archive is laid out, for programmers
- [RESEARCH.md](RESEARCH.md): what was tried, also in vain
- [DEVELOPMENT.md](DEVELOPMENT.md): how Furl is tested and measured
- [The source code of the engine](../crates/furl-engine/src)
