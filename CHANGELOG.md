# Changes

What is new in each version, for people who use Furl. The app shows these lines when it offers an update.

## 1.6.1

### Fixed

- The switch for Ultra in the settings was off again when you opened Furl the next time. Now it stays as you have set it.

## 1.6.0

### Important

- New: the level **Ultra**, for what is to be as small as possible. Source code gets another 10 to 12 % smaller than with Maximum, large programs 5 to 9 %, books 2 to 4 %, small databases up to a third. It takes its time for that, also to extract: up to eight times as long as Maximum.
  A switch in the settings brings it into the app, for `.furl` archives; on the command line it is `-4`. It is new, so test an archive that matters once you have made it ("Test archive", or `furl t`).
- New archives need Furl 1.6. Older versions say that they come from a newer one. The other way around, Furl opens all archives that older versions have made. One that keeps versions of a folder takes the new form as soon as you add something to it.
- If you keep versions of two folders with the same name in one archive, and Furl 1.5.7 or an older one has begun it: Furl reads all files in both of them once more, as soon as both are there. That puts right what Furl up to 1.5.6 may have mixed up in there.

### Better

- Smaller archives at every level: Silesia, a well-known mixture of files, takes 6 to 8 % less than with 1.5.7, programs for ARM64 (phones, newer Macs, Windows on ARM) 5 to 6 %, source code 1 to 3 %.
- Tables of numbers, such as tracks of GPS receivers, lists of prices and catalogues of stars, take about half as much as before, others up to a third less.
- From Balanced on, Furl also opens pictures in GIF files, and files that stand in others as letters (base64), such as the attachments of e-mails and pictures in web pages. GIF files get a quarter to a third smaller, a mailbox full of attachments 20 to 33 %. When you extract them they are the very same files again.
- Programs with many small pictures inside, as most have today, are packed much quicker from Balanced on: Notepad++ in a tenth of the time, VLC in two thirds of it.
- Maximum packs large mixed files, programs and folders of source code up to 15 % quicker, and needs a sixth to a third less memory. Balanced needs up to a third less for folders of small files. Everything else takes about as long as before, Fast up to 5 % longer.
- Folders with thousands of small files are extracted up to 12 % quicker, and archives with very many files open in two thirds of the time. On a PC that has hardly any memory free, everything takes up to a third less time.
- Archives that keep versions stand more damage: without their first 64 bytes nobody could open them, so there are two copies of these now.
- Archives with a password: Furl also notices if somebody has changed the beginning of the file, which says where everything lies. Contents and names were safe before as well.
- 7z archives open as well if they are packed with Zstandard, as a 7-Zip with additional codecs makes them. Furl called them damaged. If it does not know how an archive is packed, it says just that now.
- `furl i` says which Furl has written an archive.
- Experimental, on the command line: `furl m system.furl C: --disk` keeps an image of the whole disk that a drive lies on, with everything that a PC needs to start. It is extracted as a virtual disk (.vhdx); nothing is ever written to a real drive.
- Linux: there is a package for processors with ARM64 as well. It makes the same archives.

### Fixed

- An archive with two versions: if the 4 KB that tell of the second one were damaged, Furl showed the first one as if there had never been another. Now it says so.
- An archive with more than a hundred million files could be made, but not opened again.
- Right-click menu ("Show more options"): Windows asked "Do you want to open this file?" when you packed a script or a program from the internet. It no longer does.

## 1.5.7

### Important

- Security: opening an `.lz4` file with `furl` could start a program. If a program called `lz4.exe` lay in the same folder, for example from the same download, the library of Windows that Furl uses for such files ran it. On Windows 10 the same went for
  `.zst`, `.lz` and `.lzma` files with programs called `zstd.exe`, `lzip.exe` and `lzma.exe`. All versions of the command line tool since 1.0 have this mistake. The app started nothing when it was opened from Explorer. This one closes it for both. Self-extracting archives never had it.
- Security: "Show folder" in the app could start a program as well, if `Harbour.exe` lay beside the folder `Harbour` that had just been extracted. The same went for opening a file without an ending, such as `readme`, with `readme.exe` beside it. Now Furl opens exactly what was meant.
- Security: drivers of graphics cards, and what other programs have added to Explorer, load libraries into Furl. If Windows did not have one of them it also looked in the folder of the archive. Furl forbids that now.
- If you have extracted a TAR archive with a ZIP file in it: if that lay at the end, Furl took it for the whole archive. It only extracted what is in there, and mostly said that all is well. The same went for 7z archives without compression, for ZIP files
  in parts (`.zip.001`) and for archives that broke off there. All earlier versions have this mistake. Your archives are fine: extract them again with this one.
- If you use `--keep`: in rare cases the last backup of a file could be deleted while the file itself could not be read. That happened with links to folders, with a drive that went away while Furl was at work, and with two folders of the same
  name in one backup. Now it stays, and so do the earlier versions.
- If you keep versions: a new version could have a file as it was before its last change, without a word. That concerns files with a second name (hard link) and files that a program still had open. The next version that you make puts it right.
- If two folders or files with the same name go into one backup: if both had a file with the same name, size and date but other contents, and one of these went away, the new version could have its contents for the other one. Furl reads such files now.
  If you have such a backup, make the next version once with `furl s ... --read-all`: then it is right.
- On Linux, if several people change the same archive: what one of them had added could be lost if another one was at work at the same moment. Now the second one hears that the archive is open.

### Better

- Damaged `.furl` archives: Furl extracts every file that the damage has not reached and names the others, instead of stopping at the first bad place. `furl t` and "Test archive" name all damaged files, also in ZIP and 7z archives.
- Windows 11: "Furl" is in the menu that opens with a right click, no longer only under "Show more options". In the newest Windows all apps are under "App extensions" there; "Customize menu", the last line, brings Furl up from there. A copy that
  you have only unpacked stays in the old menu, because Windows wants an administrator for that.
- Windows 10: Furl makes `.7z`, `.tar.xz` and `.tar.bz2` archives there, and TAR archives with names in all languages. Until now that failed, because the library of Windows 10 cannot do it. `.tar.zst` and ZIP files with rare methods can be opened there now; to make `.tar.zst` takes Windows 11.
- Simplified Chinese (简体中文): the app takes the language of Windows, and the globe in the settings changes it at once. The command line and the right-click menu are still English.
- The app starts about three times as quick: on a fast PC the contents of an archive can be seen 50 ms after a double click.
- "Furl here" begins at once. It used to wait up to a second for more files; now it asks Explorer how many are selected.
- The PC does not go to sleep while Furl packs, extracts or tests. The screen may, and so may the PC during a pause.
- Better animations: the roll turns evenly, a finished one is pulled tight, and an unfurled ribbon opens without a jump.
- Compact UI is easier to read: text is as large as in the normal look, and as much fits into a window as before.
- "Replace" while extracting only counts for the file that you were asked about. If another one is there by then, Furl asks again.

### Fixed

- An archive with versions whose newest state cannot be read, after a power failure for example: Furl went back to the state before that, and mostly did not say so. Now it does everywhere, and the command line ends with 1. The next snapshot puts it right.
- A folder that you add no longer removes a file of the same name from the archive. Both stay, and one gets a number when they are extracted.
- `furl f 4-99` is refused if there is no version 99, instead of deleting everything from 4 on.
- Adding to an archive or deleting from it is safe if the power fails right afterwards. With versions it always was.
- What `-x` or `--links-outside skip` leaves out stays out. In rare cases it came back from the version before.
- A file that seemed empty, and whose drive went away before it was read, went into the archive as an empty one. Now Furl names it.
- While Furl asks about links, a file or folder can become a link itself. Nothing gets into the archive that way any more.
- "Skip" while extracting: Furl wrote its file all the same if the one in the way was gone by the time you answered.
- A damaged TAR, ZIP or 7z file from which you take a single folder: Furl says that something may be missing, and `furl l` that the archive is damaged.
- ZIP files in parts (`.zip.001`): Furl always notices if the last part is missing.
- A `.furl` file whose beginning is full of zeros no longer passes for an empty archive that is in order.
- 7z and ZIP files from Linux: devices and pipes no longer come out as empty files. Furl names them and leaves them out.
- Linux: files in `/proc`, `/sys` and the like no longer go into archives as empty files; Furl names them. In 7z archives from Windows that are changed on Linux, files keep their attributes.
- Names and comments in an archive can no longer pass for something that Furl itself says, and names with hidden marks that turn text around show these marks.
- When Windows had no memory left, Furl could end without a word and leave an unfinished file behind. Now it says so and clears up; fewer threads (`-t 4`) take less.
- Ctrl+C while Furl asks for a password always ends it.
- Windows 10: at its question for the password of an archive, `furl` takes more than 254 letters. It called a longer password wrong.
- A name that is too long for the disk is called that. Furl said that it "was not found".
- The app: if an archive has a file and a folder of the same name, "Delete" takes the one that you have chosen. Of the folder it used to take the file.
- The app: `Docs` and `docs` in one archive are one folder, as they are for Windows. They looked like two, but deleting one took both, and extracting from inside of one left files out.
- The app asks before a new file takes the place of one whose name has the same letters in another case.
- The app, with more than 30,000 files in the list: "Unfurl selected" could extract everything if you had pressed the down arrow before the search was done. And after a change the list stays where it was.
- The app: what you change in the settings stays, also if several windows are open.
- The app: files whose names Windows does not take, such as `aux.txt`, can be opened with a double click and dragged out.
- The app: if Furl comes upon a mistake of its own during a job, it says so. Its window would have waited for ever.
- The app: if the PC is shut down during a job, Furl clears up first. If the disk is full in the middle of extracting, it says where that is which there was room for.
- The app: an update whose download breaks off says so, and so does a second window that wants to update at the same time.
- The app: "Test archive" uses no more processor threads than the settings allow, and the totals after a job count only what was really packed or extracted.
- Windows 11: with more than 15 files selected the menu could have an empty entry "Furl" on top. With the updates of Windows it is gone.

## 1.5.6

- Important if you use `-p`: a password for something new in a `.furl` archive that has none did nothing. `furl a` and `furl s` stored it openly and did not say so. Now Furl refuses, and leaves the archive as it is.
  If you have added something with a password to such an archive, make a new one with the password. New archives, those that had a password already, and ZIP and 7z files were never affected.
- `-p ""`, as from a script whose variable is empty, no longer makes an archive that is open to everybody: `a`, `s` and `m` refuse it.
- Versions of a folder: if a file had been renamed or moved and later came back under its old name, for example as a copy, Furl could not add another version from then on. It said that it or the disk had made a
  mistake, and the same happened the next time. Nothing in the archive was lost or damaged. It works now, also in archives that have been made before.
- Right-click menu: the entry "Furl" is there however many files and folders you select. Until now it was gone as soon as there were more than 100.
- New: while Furl works, two meters show how much of the processor and of the memory it uses itself, in the small window as well.
- New: the app asks about links. Those in a folder can lead to something outside of it, which then goes into the archive as well. Now Furl asks before it does that: it shows these links and what they lead to, and you can include
  what is there or leave it out. If there are links to other places again in what you include, it shows you those as well. The command line goes on as before, but says so, and names one of them; `--links-outside skip` leaves them all out and names each, `--links-outside ask` asks. Files in
  the cloud (OneDrive) and on volumes with deduplication are no links and are always packed.
- New: background mode. `Background` stands beside `Pause` while Furl works, in the small window as well: the job goes on, but everything else on the PC gets the processor and the disk first, so that
  nothing stutters. Another click brings back full speed. On the command line it is `--background`, for backups that run on the side.
- When a job is done, Furl shows everything that it knows about it: files and folders, sizes, speed, how much of the processor was in use on average and at most, and the most memory.
- New: "Compact UI" in the settings makes everything smaller, in all windows, so that more fits into them. Text only gets a little smaller, so that it stays easy to read.
- Maximum could not pack a TAR file or the image of a disc in which photos come after a recording that does not say how long it is, as programs write it that record into a pipe. Furl said that it had made a mistake and
  kept no archive. Archives that it did make were never affected.
- Versions of a folder: if a drive or a network folder goes away while Furl is at work, its files no longer count as deleted. The new version keeps their last contents, and `--keep` leaves all earlier versions in place this time.
- Versions of a folder: if several links lead to the same folder, and a file in there is open in another program just when Furl goes there by another link than the last time, the new version keeps its last contents. Until now the file
  was missing from it, and `--keep` could delete the versions that had it.
- An archive never has an older copy of itself in it. Until now that could happen if the archive lies in the folder that is packed, and a link or a second name (hard link) leads to it.
  On some network drives, and probably on memory sticks, it happened without any link as soon as such an archive was made or changed a second time. Extracting an archive there can no longer replace the archive itself either.
- `-x` leaves something out also where a folder is missing at the moment and the new version takes its last contents from the one before.
- Extracting never replaces a file that nobody has been asked about. Until now that happened to one that another program made after Furl had looked and before it wrote its own, also with "Skip" and "Keep both". Now Furl asks about
  such files, or does with them what was said about all others.
- Several copies of Furl can no longer undo each other's work: if two of them added something to the same ordinary archive at the same time, both said that it had worked, but only what the last one had added was in there. Now one of them goes first, and
  the other says that the archive is open. The same goes for two that make an archive of the same name, and for other programs that change it meanwhile. On most disks an archive can also be changed now while another window of Furl has it open.
- While Furl asks about links, somebody can let one of them lead to another place. Nothing from there gets into the archive any more without a question of its own, whatever the answer was.
- Archives that unpack themselves only open a file that they have just unpacked. If another one of the same name, size and time was there already and you chose to skip or to keep both, that one was opened.
- An image of a disk whose table of partitions was damaged in a certain way kept Furl busy for ever.
- Quicker while Windows has hardly any memory free, as on a PC that has been busy for hours: up to a third less time to pack and to unpack, most at Maximum. Otherwise as quick as before. Furl had asked for memory in a way that only pays while much of it is free.
- A theme that you choose in one window is there in all others at once. Until now, a window that had been open before could bring the old one back when it was closed.

## 1.5.5

- Important if you pack folders with links to files in them (symbolic links): in `.furl` archives they came out as empty files, in all versions so far, and Furl did not say so. Now what they lead to
  is packed, as it always was for ZIP and 7z. Archives that have been made before do not have these contents, so pack such folders again. Ordinary files were never affected, nor were
  shortcuts and files in the cloud.
- Links to folders are followed as well; until now they became empty folders. Furl names what it leaves out: links that lead to nothing or to a whole drive, and those that lead back to a folder that
  they lie in, unless that is packed anyway.
- Versions of a folder: if a file or folder cannot be read, the new version keeps its last contents, also behind a link whose drive is missing. Until now a file could be missing from the first
  snapshot of an ordinary archive, and a folder could come back from an older version. When that happens, `--keep` leaves all earlier versions in place this time.
- On Windows, choosing a file by name on the command line could extract, exclude or delete a second file as well, for example both `Maße.txt` and `Maẞe.txt`.
- Extracting a folder where a file of the same name already stands leaves that file's time and attributes alone and reports the conflict.
- Command line: `furl t` now uses the number of threads set with `-t`. `furl x` and `furl d` recognise folders by name even when only the files below them are listed in the archive.

## 1.5.4

- New: a pause. While Furl packs, extracts or tests, `Pause` stands beside `Cancel`, in the small window as well. The disk and the processor are free until you press `Resume`, and the time that is
  left stays right. What Windows has already taken over may still go to the disk for a few seconds.

## 1.5.3

- Archives that keep versions: deleting old versions could fail, also with `--keep`, and in rare cases adding a new one. Furl said that what was written could not be read, or that it had made
  a mistake, and the same happened the next time. Nothing was lost in either case. It works now, also in archives that have been made before.

## 1.5.2

- Files that are replaced stay until the new ones are complete and have been checked. Until now the old one was deleted first: after a damaged archive, a full disk or a click on
  Cancel it was gone. For a moment there has to be room for both.
- Extracting never replaces the archive that is being extracted, if it has something in it with its own name. All other files come out as usual.
- Versions of a folder: if a folder or a drive that you name is not there, the new version keeps what it had the last time, and `--keep` does not delete any versions then. Until now such a
  version was empty, and with `--keep 1` it was the only one left.
- Command line: `furl x` no longer replaces files when nobody can be asked, as in a script or with `-q`. They stay as they are and the exit code is 1; `-y` replaces them. `-v` is only
  taken by commands that read: `d` with an old version deleted from the latest one. `-x` also goes for files that you name yourself.
- Extracting and deleting a folder mean the same files now, also in ZIP files from elsewhere that have both "Docs" and "docs".
- Text fields: the first arrow key moves the caret by one letter, and no longer to the beginning.
- Archives that have been cut into more than 999 parts can be opened, and if a part is missing Furl says which one.
- ZIP files in which some files have another password: those are no longer called damaged.
- Furl takes the libraries of Windows only from Windows' own folder, and cancelling the search for updates is safe.

## 1.5.1

- Important if you use Maximum: Furl 1.5.0 could make an archive that nobody could open again, although it said that all went well. That could happen when the
  same small pictures lay in several places, for example in a folder and in the image of a disc. It does not happen any more, and Furl 1.5.1 opens those archives:
  nothing in them is lost.
- Before Furl says that an archive is done it now reads its table of contents once more, like everybody who opens it. If that ever fails the new archive is not kept,
  and the one that was there before stays as it was.

## 1.5.0

- New: archives that keep versions. Choose "Keep versions" for a new archive, or "Versions" in an open one. Whenever you add the folder again, only what has changed is read and
  stored: a few kilobytes for 50 changed files of 4,500, in less than a second. Look into any version, extract it, or delete those you no longer need, which gives back their
  space. If the PC goes off in the middle, all earlier versions are still there. Command line: `furl s`, `v` and `f`.
- Balanced makes large folders a quarter smaller: many files of a few hundred kilobytes, more than 300 MB in all, like a program with everything that belongs to it or
  what a compiler leaves behind. 6 GB of the latter: 785 MB instead of 1,066, and 947 with 7-Zip at its strongest setting. It takes longer than before, but still
  less than with zstd.
- Balanced is a lot quicker for files that are packed already, packages and Office documents for example: a sixth of the time to pack, a third to extract. It only opens
  what is worth its time now; such archives get larger than with 1.4, but stay smaller than those of 7-Zip. Maximum opens everything, as before.
- Fast makes folders of small files 5 to 12 % smaller, for a little more time.
- Uncompressed sound gets a good deal smaller at every level. Recordings with 16 bits take about a fifth less than with 1.4; those with 24 bits or 32-bit floats, which Furl did
  not recognise before, 30 to 60 % less.
- Photographs get a fifth smaller with Maximum. Furl knows how JPEG works now, and makes the very same files again when you unpack, bit for bit.
- Lists of identifiers and checksums get as small as they should: tables full of GUIDs or hashes came out at their full size with Maximum and hardly smaller with
  Balanced, now at a fifth.
- Maximum takes about a tenth less time for source code and other text, for archives of the same size.
- Extracting much text that was packed with Maximum: from about a gigabyte on 1.3 to 1.8 times as fast on PCs with a graphics card that has memory of its own and a
  driver for Vulkan 1.3. Every block that comes from the card is checked, and without a card everything works as before. `furl --no-card` does without it.
- New: Furl for Linux, the command line tool for x86-64. Unpack `furl-1.5.0-linux-x64.tar.gz` and start `./furl`. Archives are the same as on Windows; the rights of files, symbolic links
  and names that Windows does not take are kept. For kinds other than .furl and .zip it uses the libarchive and 7-Zip of the system.
- New in the command line, and experimental for now: images of drives. `furl m backup.furl D:` keeps a whole drive as another version, without free space, page file and hibernation file, also while it is in
  use. It is extracted as a virtual disk (.vhdx), which Windows opens with a double click. There is no restore that a PC could start from. Files with the contents of a disk (.vhdx, .img) work as well. Drives in use need administrator rights.
- Fixed: an archive could come out damaged if a file in it had been packed in a very unusual way before, with more than 16 MB in a single block. The packers that we
  know do not do that. Since 1.4 Furl opens such files.
- A self-extracting archive that is started with `-y` only unpacks. It no longer opens the file that its maker has suggested, because nobody has been asked.
- Fixed: `furl d` failed if the password had been typed in instead of given with `-p`.
- New archives can only be opened by Furl 1.5 and later; earlier versions say that they were made by a newer one. This version opens all that earlier ones have made.

## 1.4.2

- Fixed: Furl could crash while it extracted large folders, usually after a few seconds. That happened if something in a later part of the archive also
  occurs in a big file (100 MB and more) further in front. Nothing is wrong with such archives: this version extracts them.

## 1.4.1

- "Furl here" in the right-click menu no longer makes self-extracting archives after you have made one in the app. That choice is for one archive only
  and is not remembered; all other kinds still are.

## 1.4.0

- New: files that are packed already get smaller, too. Furl opens what is packed inside of files, compresses the contents in its own way, and makes the very
  same files of them again when you unpack, bit for bit. That goes for ZIP, JAR, APK, NuGet, DOCX and the like, GZIP, PNG pictures, PDF, and for programs and installers
  with such data in them. If the contents also lie beside such a file, it takes next to nothing. The folder of a released program: 40 MB instead of 96, and 93 with 7-Zip
  at its strongest setting.
- Balanced and Maximum do that; they take longer for such files. Fast leaves them as they are. Archives with opened files can only be read by Furl 1.4 and later,
  earlier versions say that they were made by a newer one.
- New: self-extracting archives. Choose `.furl.exe` as the kind of a new archive, and it unpacks itself on any PC with Windows 10 or 11, for people who do not
  have Furl. You can suggest a file that is opened afterwards, a setup.exe for example. It takes 1.6 MB more. Windows usually hides ".exe", so such an
  archive is seen as "name.furl" with Furl's icon.
- They can be protected with a password, opened with Furl and changed like any other archive. For the command line there are `-sfx` and `--open`, and the
  archives themselves understand `-s`, `-y`, `-o` and `-p`.
- Self-extracting archives of 7-Zip and WinRAR also open when their file names are encrypted, and when you drop them on the window.
- Adding files to a self-extracting archive of 7-Zip no longer turns it into something that cannot be started. Furl leaves those as they are now.

## 1.3.1

- The right-click menu has one entry now, "Furl", with all commands in its submenu. Up to now there were as many as five on an archive.

## 1.3.0

- Archives of more than 256 MB get smaller, often by a lot: whatever repeats anywhere in them is stored only once now, however far apart it is. Before,
  Furl only found it nearby. Build folders, backups and several versions of a project gain most. One folder of 7.3 GB got 24 % smaller
  at every level; with Maximum it is 11 % smaller now than with 7-Zip at its strongest setting. Packing it takes less time than before.
- Such archives can only be opened by Furl 1.3 and later; earlier versions say that they were made by a newer one. All others can still be opened by
  every version.
- Sounds in stereo inside of tar files get smaller with Maximum.

## 1.2.0

- Furl is installed for everybody who uses the PC now, in Program Files. That is why Windows asks for administrator rights when it is installed
  or updated. The copy that you have, which was for you alone, moves over by itself, and your settings stay.
- Jobs from the right-click menu have a small window of their own. When all went well it closes after a second; Settings can change that, under
  Explorer.
- New in the right-click menu: "Furl here" packs files and folders at once and asks nothing.
- `.furl` files open with Furl from now on. The installer can also offer Furl for ZIP, 7z, RAR and other archives.
- Cancelling and closing work at once, whatever kind of archive Furl is busy with.
- Old ZIP archives: the app shows names with letters like ä or é correctly now, as the command line did before, and it takes passwords with
  such letters that other programs have set.
- Damaged ZIP archives: every file that cannot be extracted is reported now.
- Furl no longer changes TAR archives with several global headers in a way that makes them unreadable.
- Furl is written in Rust now, no longer in C++. It makes the same archives as before, just as fast.

## 1.1.1

- The installer adds Furl to the right-click menu of files, folders and archives, unless you untick that. An update leaves the menu as it is:
  the switch for it is in Settings, under Explorer.
- An update no longer takes `furl` out of the command line (PATH). If that has happened to you, start the installer once more and tick the box
  for it.

## 1.1.0

- The standard level (Balanced, `-2`) packs large files about twice as quickly and unpacks them a little sooner. For that their archives get
  larger: by 8 % for mixed data and up to 16 % for programs. Most are still smaller than those of 7-Zip at its strongest setting. Who wants
  them as small as before takes Maximum.
- Folders full of small files, such as source code, are packed more thoroughly: they take up to a third longer than before and get up to 3 %
  smaller, most of them smaller than with 7-Zip.
- Maximum (`-3`) takes a fifth to a half less time, for archives of the same size, and a third less memory for large ones.
- Large archives: less time is lost between their parts.
- Archives made by this version can be opened with 1.0 as well, and the other way round.
- `furl --version` and `furl --help` do what everybody expects.

## 1.0.0

- The first release: the `.furl` format, an app and a command line tool for Windows.
- Opens ZIP, 7z, RAR, TAR, ISO, CAB and many other archives; creates and changes ZIP, 7z and TAR.
- Looks for updates and installs them when you want it.
