# Benchmarks

How Furl compares with 7-Zip and zstd in size, speed and memory. We extracted every archive again and compared it byte for byte. Nothing is left out, so you also see where other programs do better.

<!-- evidence: graph-overview -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/overview-dark.svg">
  <img alt="Archive size and time per 1 GB. Furl Fast: size 257 MB, time to pack 1.52 s, time to unpack 1.49 s; Furl Balanced: size 218 MB, time to pack 3.39 s, time to unpack 2.56 s; Furl Maximum: size 197 MB, time to pack 9.34 s, time to unpack 3.63 s; Furl Ultra: size 171 MB, time to pack 19.3 s, time to unpack 9.55 s; zstd: size 326 MB, time to pack 2.30 s, time to unpack 3.06 s; 7-Zip: size 244 MB, time to pack 103 s, time to unpack 10.6 s; 7-Zip Ultra: size 235 MB, time to pack 145 s, time to unpack 11.6 s" src="images/overview-light.svg">
</picture>
<!-- end -->

<!-- evidence: levels -->
In our tests across 14 public datasets, **Balanced**, the default setting, produced archives 7% smaller than 7-Zip Ultra on average. Furl compressed the files 43x as fast and extracted them 5x as fast.

- **Fast** compressed and extracted files faster than zstd and produced archives 21% smaller than zstd.
- **Maximum** produced archives 16% smaller than 7-Zip Ultra and compressed files 16x as fast.
- **Ultra** produced the smallest archives, 27% smaller than 7-Zip Ultra. Compression and extraction both took longer than with Maximum. Ultra is experimental and off by default.
<!-- end -->

## By file type

<!-- evidence: graph-kinds-levels -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/kinds-levels-dark.svg">
  <img alt="Smaller or larger than 7-Zip Ultra? Packages, packed files: Balanced −22%, Maximum −24%, Ultra −31%; Sound: Balanced −13%, Maximum −13%, Ultra −16%; Office files, PDF, mail: Balanced −13%, Maximum −23%, Ultra −32%; Databases, science, maps: Balanced −10%, Maximum −10%, Ultra −18%; Games and 3D: Balanced −9%, Maximum −10%, Ultra −19%; Windows and Linux programs: Balanced −8%, Maximum −8%, Ultra −20%; Photographs and pictures: Balanced −7%, Maximum −11%, Ultra −18%; Other text (JSON, XML, logs): Balanced −7%, Maximum −7%, Ultra −24%; Source code: Balanced −4%, Maximum −4%, Ultra −21%; Programs for ARM, Java, web: Balanced −2%, Maximum −3%, Ultra −15%; Fonts and translations: Balanced −1%, Maximum −2%, Ultra −14%; Video: Balanced +5%, Maximum −4%, Ultra −4%" src="images/kinds-levels-light.svg">
</picture>
<!-- end -->

<!-- evidence: kinds-used -->
There are two folders of most file types, with different files. We use the first ones to find out where Furl can get better. The second ones are only measured once a change is finished, and Furl does just as well with them: at Balanced, they get 7.1% smaller on average than with 7-Zip Ultra, and the first ones 7.4%. [All file types](BENCHMARKS-KINDS.md)
<!-- end -->

## Public datasets

<!-- evidence: graph-public -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/public-dark.svg">
  <img alt="Smaller or larger than 7-Zip Ultra? 9,000 tiny files (JSON): Balanced −39%, Maximum −40%, Ultra −53%; Recorded sounds (WAV): Balanced −37%, Maximum −37%, Ultra −37%; Photographs (PNG): Balanced −11%, Maximum −20%, Ultra −22%; A large table of numbers: Balanced −10%, Maximum −17%, Ultra −37%; A neural network: Balanced −7%, Maximum −7%, Ultra −7%; Log files of servers: Balanced −6%, Maximum −15%, Ultra −52%; PDF and Office files: Balanced −4%, Maximum −22%, Ultra −28%; Wikipedia as text: Balanced −1%, Maximum −7%, Ultra −9%; Photographs (JPEG): Balanced −0.7%, Maximum −24%, Ultra −24%; A system, Ubuntu: Balanced +1%, Maximum −17%, Ultra −22%; A game: Balanced +3%, Maximum −4%, Ultra −16%; A 3D scan: Balanced +4%, Maximum +2%, Ultra −27%; Source code of Linux: Balanced +13%, Maximum −2%, Ultra −19%; A program with its libraries: Balanced +13%, Maximum −7%, Ultra −10%" src="images/public-light.svg">
</picture>
<!-- end -->

Others made and published these datasets, so you can download them and check our numbers. [What's in them, results for LZ4, xz, Brotli, ZPAQ and others, and how to run it yourself](BENCHMARKS-PUBLIC.md)

## Memory

<!-- evidence: graph-memory -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/memory-dark.svg">
  <img alt="Memory usage. Furl Fast: to pack 241 MB, to unpack 181 MB; Furl Balanced: to pack 404 MB, to unpack 241 MB; Furl Maximum: to pack 605 MB, to unpack 315 MB; Furl Ultra: to pack 651 MB, to unpack 249 MB; zstd: to pack 76.2 MB, to unpack 13.3 MB; 7-Zip: to pack 599 MB, to unpack 159 MB; 7-Zip Ultra: to pack 1,151 MB, to unpack 158 MB" src="images/memory-light.svg">
</picture>
<!-- end -->

Furl uses several times as much memory as zstd, and a few gigabytes for very large folders. On a PC with little memory, it makes do with less.

## Performance with fewer CPU cores

<!-- evidence: graph-threads-pack -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/threads-pack-dark.svg">
  <img alt="Compression with fewer threads. Furl Balanced: 1 thread 2.07 s, 4 threads 0.60 s, all 24 0.26 s; zstd: 1 thread 0.36 s, 4 threads 0.16 s, all 24 0.17 s; 7-Zip Ultra: 1 thread 37.7 s, 4 threads 24.7 s, all 24 24.7 s" src="images/threads-pack-light.svg">
</picture>
<!-- end -->

<!-- evidence: graph-threads-unpack -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/threads-unpack-dark.svg">
  <img alt="Extraction with fewer threads. Furl Balanced: 1 thread 1.06 s, 4 threads 0.31 s, all 24 0.12 s; zstd: 1 thread 0.16 s, 4 threads 0.16 s, all 24 0.16 s; 7-Zip Ultra: 1 thread 0.74 s, 4 threads 0.76 s, all 24 0.75 s" src="images/threads-unpack-light.svg">
</picture>
<!-- end -->

Furl does more work on your files than zstd, and gets its speed from using all cores at once. The fewer cores you have, the further zstd is ahead.

## Was Furl made to fit its benchmarks?

<!-- evidence: graph-fit -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/fit-dark.svg">
  <img alt="Data used during development, and other data. 7 sets used to improve Furl: Balanced −9%, Maximum −25%, Ultra −29%; 6 other sets of our own: Balanced −6%, Maximum −18%, Ultra −23%; 14 public datasets: Balanced −7%, Maximum −16%, Ultra −27%" src="images/fit-light.svg">
</picture>
<!-- end -->

We use seven of our own datasets to improve Furl, and it does best with those, as the first row shows. The other two rows are the ones that count: we only measure the six other sets once a change is finished, and the public datasets were chosen by others.

Furl doesn't contain anything from these files, no dictionary and no word list. It only comes with typical statistics about programs (106 KB), which give it a head start with code for Intel and AMD processors.

## All tables

<!-- evidence: measured-with -->
Our own sets, with Furl 1.7.0, 7-Zip 26.06 and zstd 1.5.7.
<!-- end -->

<!-- evidence: graph-own -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/own-dark.svg">
  <img alt="Smaller or larger than 7-Zip Ultra? Sounds of games and programs: Balanced −25%, Maximum −25%, Ultra −25%; A large project in Rust: Balanced −17%, Maximum −19%, Ultra −23%; Windows programs as one TAR file: Balanced −17%, Maximum −26%, Ultra −30%; Sounds and photographs as one TAR file: Balanced −16%, Maximum −35%, Ultra −35%; Sounds and photographs: Balanced −11%, Maximum −31%, Ultra −31%; Python's source code: Balanced −11%, Maximum −14%, Ultra −25%; Silesia, one large file: Balanced −9%, Maximum −20%, Ultra −26%; Windows programs: Balanced −5%, Maximum −15%, Ultra −19%; 166 kinds of files in one folder: Balanced −4%, Maximum −11%, Ultra −15%; 173 kinds of files in one folder: Balanced −4%, Maximum −12%, Ultra −15%; Packages: Balanced −4%, Maximum −52%, Ultra −57%; Go's source code: Balanced −3%, Maximum −3%, Ultra −17%; Other packages: Balanced −0.7%, Maximum −40%, Ultra −47%; Other photographs: Balanced −0.3%, Maximum −21%, Ultra −21%; Another project in Rust: Balanced +2%, Maximum −0.7%, Ultra −8%; Python's source code as one TAR file: Balanced +10%, Maximum −14%, Ultra −24%" src="images/own-light.svg">
</picture>
<!-- end -->

Each dataset on its own, with a graph and a table:

<!-- evidence: own-tables -->
<details open>
<summary><b>Silesia, one large file</b>, 212 MB</summary>

The well-known mix of texts, tables, programs and pictures as one TAR file.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/own/silesia-tar-dark.svg">
  <img alt="Silesia, one large file. The table below has the numbers." src="images/own/silesia-tar-light.svg">
</picture>

| | size | of original | pack: best / middle | MB/s | unpack: best / middle | MB/s | memory pack / unpack |
|---|---:|---:|---:|---:|---:|---:|---:|
| Furl -1 | 54,220,878 | 25.58% | 0.146 / 0.148 s | 1,452 | 0.091 / 0.094 s | 2,329 | 207 / 270 MB |
| **Furl -2** (default) | 44,506,251 | 21.00% | 0.303 / 0.312 s | 699 | 0.197 / 0.198 s | 1,076 | 687 / 497 MB |
| Furl -3 | 39,057,427 | 18.43% | 1.070 / 1.082 s | 198 | 0.335 / 0.343 s | 633 | 1,033 / 805 MB |
| Furl -4 | 36,140,516 | 17.05% | 3.503 / 3.692 s | 61 | 1.417 / 1.443 s | 150 | 979 / 586 MB |
| zstd (default, -3) | 66,218,492 | 31.24% | 0.259 / 0.264 s | 818 | 0.215 / 0.218 s | 986 | 96 / 11 MB |
| zstd -T0 | 66,218,492 | 31.24% | 0.188 / 0.198 s | 1,127 | 0.215 / 0.219 s | 986 | 195 / 11 MB |
| zstd -1 | 73,292,293 | 34.58% | 0.143 / 0.144 s | 1,482 | 0.186 / 0.187 s | 1,140 | 34 / 9 MB |
| zstd -19 -T0 | 52,849,006 | 24.93% | 21.137 / 21.137 s | 10 | 0.259 / 0.259 s | 818 | 868 / 17 MB |
| 7-Zip (default, -mx5) | 49,610,026 | 23.41% | 25.155 / 25.155 s | 8 | 1.069 / 1.069 s | 198 | 953 / 270 MB |
| 7-Zip -mx9 | 48,690,074 | 22.97% | 54.178 / 54.178 s | 4 | 1.613 / 1.613 s | 131 | 2,191 / 268 MB |

</details>

<details>
<summary><b>Python's source code</b>, 101 MB, 4,498 files</summary>

Of version 3.12.4.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/own/py-dark.svg">
  <img alt="Python's source code. The table below has the numbers." src="images/own/py-light.svg">
</picture>

| | size | of original | pack: best / middle | MB/s | unpack: best / middle | MB/s | memory pack / unpack |
|---|---:|---:|---:|---:|---:|---:|---:|
| Furl -1 | 22,012,119 | 21.79% | 0.168 / 0.172 s | 601 | 0.926 / 1.073 s | 109 | 273 / 284 MB |
| **Furl -2** (default) | 17,875,137 | 17.70% | 0.597 / 0.601 s | 169 | 1.008 / 1.028 s | 100 | 704 / 404 MB |
| Furl -3 | 17,122,251 | 16.95% | 0.929 / 0.939 s | 109 | 1.044 / 1.105 s | 97 | 628 / 567 MB |
| Furl -4 | 14,983,002 | 14.83% | 1.946 / 2.022 s | 52 | 1.235 / 1.256 s | 82 | 750 / 372 MB |
| tar + zstd (default, -3) | 26,524,223 | 26.26% | 0.541 / 0.550 s | 187 | 2.124 / 2.319 s | 48 | 81 / 16 MB |
| tar + zstd -T0 | 26,524,223 | 26.26% | 0.549 / 0.564 s | 184 | 2.040 / 2.334 s | 50 | 127 / 16 MB |
| tar + zstd -1 | 28,484,886 | 28.20% | 0.511 / 0.522 s | 198 | 2.051 / 2.247 s | 49 | 33 / 15 MB |
| tar + zstd -19 -T0 | 21,071,312 | 20.86% | 14.741 / 14.741 s | 7 | 2.141 / 2.141 s | 47 | 480 / 23 MB |
| 7-Zip (default, -mx5) | 20,579,422 | 20.37% | 19.749 / 19.749 s | 5 | 3.943 / 3.943 s | 26 | 405 / 130 MB |
| 7-Zip -mx9 | 20,021,495 | 19.82% | 23.786 / 23.786 s | 4 | 4.011 / 4.011 s | 25 | 1,061 / 129 MB |

</details>

<details>
<summary><b>Packages</b>, 260 MB, 392 files</summary>

60 for .NET, 119 for Java and 213 for Rust: ZIP and GZIP files, which Furl opens and rebuilds.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/own/packages-dark.svg">
  <img alt="Packages. The table below has the numbers." src="images/own/packages-light.svg">
</picture>

| | size | of original | pack: best / middle | MB/s | unpack: best / middle | MB/s | memory pack / unpack |
|---|---:|---:|---:|---:|---:|---:|---:|
| Furl -1 | 231,835,738 | 89.18% | 0.219 / 0.230 s | 1,187 | 0.198 / 0.202 s | 1,313 | 542 / 477 MB |
| **Furl -2** (default) | 219,699,055 | 84.51% | 0.544 / 0.561 s | 478 | 0.321 / 0.338 s | 810 | 803 / 754 MB |
| Furl -3 | 108,505,036 | 41.74% | 6.099 / 6.204 s | 43 | 2.036 / 2.060 s | 128 | 1,781 / 1,355 MB |
| Furl -4 | 98,119,929 | 37.74% | 12.361 / 12.573 s | 21 | 6.167 / 6.336 s | 42 | 2,390 / 1,153 MB |
| tar + zstd (default, -3) | 236,523,062 | 90.98% | 0.387 / 0.399 s | 672 | 0.545 / 0.590 s | 477 | 102 / 16 MB |
| tar + zstd -T0 | 236,523,062 | 90.98% | 0.396 / 0.415 s | 656 | 0.527 / 0.534 s | 493 | 186 / 16 MB |
| tar + zstd -1 | 244,791,485 | 94.16% | 0.345 / 0.361 s | 754 | 0.496 / 0.529 s | 524 | 34 / 15 MB |
| tar + zstd -19 -T0 | 228,584,719 | 87.93% | 11.426 / 11.426 s | 23 | 0.526 / 0.526 s | 494 | 1,182 / 22 MB |
| 7-Zip (default, -mx5) | 228,484,887 | 87.89% | 12.110 / 12.110 s | 21 | 2.130 / 2.130 s | 122 | 1,180 / 497 MB |
| 7-Zip -mx9 | 228,269,559 | 87.81% | 23.473 / 23.473 s | 11 | 3.123 / 3.123 s | 83 | 2,623 / 496 MB |

</details>

<details>
<summary><b>Windows programs</b>, 72 MB, 7 files</summary>

7z.dll, KernelBase.dll, Windows.UI.Xaml.dll, d3d11.dll, mshtml.dll, ntoskrnl.exe and shell32.dll.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/own/x64-dark.svg">
  <img alt="Windows programs. The table below has the numbers." src="images/own/x64-light.svg">
</picture>

| | size | of original | pack: best / middle | MB/s | unpack: best / middle | MB/s | memory pack / unpack |
|---|---:|---:|---:|---:|---:|---:|---:|
| Furl -1 | 20,829,660 | 28.87% | 0.111 / 0.112 s | 650 | 0.075 / 0.076 s | 962 | 267 / 240 MB |
| **Furl -2** (default) | 19,485,763 | 27.01% | 0.143 / 0.145 s | 504 | 0.098 / 0.102 s | 736 | 279 / 319 MB |
| Furl -3 | 17,385,835 | 24.10% | 0.425 / 0.445 s | 170 | 0.097 / 0.099 s | 744 | 459 / 321 MB |
| Furl -4 | 16,571,603 | 22.97% | 1.004 / 1.147 s | 72 | 0.690 / 0.703 s | 105 | 459 / 241 MB |
| tar + zstd (default, -3) | 31,680,159 | 43.91% | 0.137 / 0.141 s | 527 | 0.113 / 0.121 s | 638 | 99 / 16 MB |
| tar + zstd -T0 | 31,680,159 | 43.91% | 0.139 / 0.144 s | 519 | 0.098 / 0.108 s | 736 | 113 / 16 MB |
| tar + zstd -1 | 35,558,240 | 49.29% | 0.107 / 0.110 s | 674 | 0.095 / 0.100 s | 759 | 34 / 15 MB |
| tar + zstd -19 -T0 | 25,517,796 | 35.37% | 14.763 / 14.763 s | 5 | 0.129 / 0.129 s | 559 | 368 / 22 MB |
| 7-Zip (default, -mx5) | 21,627,044 | 29.98% | 16.552 / 16.552 s | 4 | 0.735 / 0.735 s | 98 | 404 / 102 MB |
| 7-Zip -mx9 | 20,496,194 | 28.41% | 16.314 / 16.314 s | 4 | 0.692 / 0.692 s | 104 | 762 / 97 MB |

</details>

<details>
<summary><b>Sounds and photographs</b>, 50 MB, 106 files</summary>

70 uncompressed sounds and 36 photos (JPEG).

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/own/media-dark.svg">
  <img alt="Sounds and photographs. The table below has the numbers." src="images/own/media-light.svg">
</picture>

| | size | of original | pack: best / middle | MB/s | unpack: best / middle | MB/s | memory pack / unpack |
|---|---:|---:|---:|---:|---:|---:|---:|
| Furl -1 | 30,254,228 | 60.66% | 0.071 / 0.073 s | 703 | 0.074 / 0.077 s | 674 | 188 / 117 MB |
| **Furl -2** (default) | 30,219,064 | 60.58% | 0.082 / 0.084 s | 608 | 0.074 / 0.075 s | 674 | 189 / 120 MB |
| Furl -3 | 23,274,768 | 46.66% | 0.512 / 0.521 s | 97 | 0.309 / 0.312 s | 161 | 314 / 162 MB |
| Furl -4 | 23,265,404 | 46.64% | 0.508 / 0.515 s | 98 | 0.295 / 0.299 s | 169 | 311 / 163 MB |
| tar + zstd (default, -3) | 41,580,732 | 83.36% | 0.113 / 0.118 s | 441 | 0.126 / 0.139 s | 396 | 97 / 16 MB |
| tar + zstd -T0 | 41,580,732 | 83.36% | 0.115 / 0.123 s | 434 | 0.121 / 0.124 s | 412 | 99 / 16 MB |
| tar + zstd -1 | 42,072,075 | 84.35% | 0.079 / 0.082 s | 631 | 0.120 / 0.124 s | 416 | 34 / 15 MB |
| tar + zstd -19 -T0 | 39,439,685 | 79.07% | 8.254 / 8.254 s | 6 | 0.129 / 0.129 s | 387 | 274 / 22 MB |
| 7-Zip (default, -mx5) | 33,872,487 | 67.91% | 6.141 / 6.141 s | 8 | 0.862 / 0.862 s | 58 | 344 / 62 MB |
| 7-Zip -mx9 | 33,852,497 | 67.87% | 6.313 / 6.313 s | 8 | 0.866 / 0.866 s | 58 | 344 / 62 MB |

</details>

<details>
<summary><b>A large project in Rust</b>, 5.9 GB, 10,061 files</summary>

With everything the compiler left there. 7-Zip Ultra ran with 12 threads, because with 24 it needs more memory than the PC has.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/own/bigfolder-dark.svg">
  <img alt="A large project in Rust. The table below has the numbers." src="images/own/bigfolder-light.svg">
</picture>

| | size | of original | pack: best / middle | MB/s | unpack: best / middle | MB/s | memory pack / unpack |
|---|---:|---:|---:|---:|---:|---:|---:|
| Furl -1 | 1,202,509,023 | 20.46% | 3.692 / 7.962 s | 1,592 | 5.489 / 5.491 s | 1,071 | 1,357 / 1,085 MB |
| **Furl -2** (default) | 782,456,299 | 13.31% | 13.007 / 13.025 s | 452 | 7.223 / 7.287 s | 814 | 1,614 / 2,230 MB |
| Furl -3 | 762,773,620 | 12.98% | 23.097 / 23.097 s | 254 | 7.054 / 7.054 s | 833 | 2,213 / 2,207 MB |
| Furl -4 | 733,762,023 | 12.48% | 56.730 / 56.730 s | 104 | 25.579 / 25.579 s | 230 | 2,736 / 2,011 MB |
| tar + zstd (default, -3) | 1,679,875,362 | 28.58% | 8.926 / 8.951 s | 658 | 22.385 / 23.456 s | 263 | 105 / 16 MB |
| tar + zstd -T0 | 1,679,875,362 | 28.58% | 8.882 / 8.896 s | 662 | 17.280 / 18.796 s | 340 | 173 / 16 MB |
| tar + zstd -1 | 1,882,642,992 | 32.03% | 8.169 / 8.181 s | 719 | 18.585 / 19.455 s | 316 | 37 / 15 MB |
| tar + zstd -19 -T0 | 1,303,412,280 | 22.18% | 179.436 / 179.436 s | 33 | 19.893 / 19.893 s | 295 | 1,720 / 23 MB |
| 7-Zip (default, -mx5) | 1,082,219,957 | 18.41% | 116.902 / 116.902 s | 50 | 21.785 / 21.785 s | 270 | 6,197 / 3,938 MB |
| 7-Zip -mx9 | 947,484,462 | 16.12% | 231.107 / 231.107 s | 25 | 23.934 / 23.934 s | 246 | 16,568 / 6,654 MB |

</details>

<details>
<summary><b>Python's source code as one TAR file</b>, 105 MB</summary>

The same files as above.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/own/py-tar-dark.svg">
  <img alt="Python's source code as one TAR file. The table below has the numbers." src="images/own/py-tar-light.svg">
</picture>

| | size | of original | pack: best / middle | MB/s | unpack: best / middle | MB/s | memory pack / unpack |
|---|---:|---:|---:|---:|---:|---:|---:|
| Furl -1 | 24,701,826 | 23.60% | 0.071 / 0.073 s | 1,474 | 0.048 / 0.050 s | 2,181 | 126 / 151 MB |
| **Furl -2** (default) | 22,058,728 | 21.07% | 0.173 / 0.178 s | 605 | 0.104 / 0.105 s | 1,007 | 466 / 221 MB |
| Furl -3 | 17,333,787 | 16.56% | 0.952 / 0.971 s | 110 | 0.190 / 0.202 s | 551 | 692 / 659 MB |
| Furl -4 | 15,182,084 | 14.50% | 2.029 / 2.067 s | 52 | 0.902 / 0.922 s | 116 | 757 / 460 MB |
| zstd (default, -3) | 26,524,475 | 25.34% | 0.128 / 0.132 s | 818 | 0.100 / 0.101 s | 1,047 | 88 / 11 MB |
| zstd -T0 | 26,524,475 | 25.34% | 0.081 / 0.085 s | 1,292 | 0.099 / 0.101 s | 1,057 | 147 / 11 MB |
| zstd -1 | 28,483,538 | 27.21% | 0.073 / 0.075 s | 1,434 | 0.088 / 0.089 s | 1,190 | 31 / 9 MB |
| zstd -19 -T0 | 21,076,456 | 20.13% | 13.545 / 13.545 s | 8 | 0.100 / 0.100 s | 1,047 | 474 / 17 MB |
| 7-Zip (default, -mx5) | 20,655,666 | 19.73% | 17.686 / 17.686 s | 6 | 0.623 / 0.623 s | 168 | 402 / 133 MB |
| 7-Zip -mx9 | 20,099,252 | 19.20% | 21.891 / 21.891 s | 5 | 0.625 / 0.625 s | 167 | 1,091 / 133 MB |

</details>

<details>
<summary><b>Windows programs as one TAR file</b>, 72 MB</summary>

The same files as above.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/own/x64-tar-dark.svg">
  <img alt="Windows programs as one TAR file. The table below has the numbers." src="images/own/x64-tar-light.svg">
</picture>

| | size | of original | pack: best / middle | MB/s | unpack: best / middle | MB/s | memory pack / unpack |
|---|---:|---:|---:|---:|---:|---:|---:|
| Furl -1 | 20,918,530 | 28.99% | 0.090 / 0.095 s | 802 | 0.064 / 0.065 s | 1,127 | 172 / 164 MB |
| **Furl -2** (default) | 19,555,542 | 27.11% | 0.121 / 0.123 s | 596 | 0.085 / 0.087 s | 849 | 178 / 244 MB |
| Furl -3 | 17,404,290 | 24.12% | 0.434 / 0.456 s | 166 | 0.088 / 0.090 s | 820 | 452 / 302 MB |
| Furl -4 | 16,600,226 | 23.01% | 1.155 / 1.188 s | 62 | 0.829 / 0.853 s | 87 | 457 / 197 MB |
| zstd (default, -3) | 31,680,151 | 43.91% | 0.113 / 0.122 s | 638 | 0.091 / 0.092 s | 793 | 97 / 11 MB |
| zstd -T0 | 31,680,151 | 43.91% | 0.077 / 0.080 s | 937 | 0.091 / 0.092 s | 793 | 122 / 11 MB |
| zstd -1 | 35,558,194 | 49.29% | 0.062 / 0.064 s | 1,164 | 0.082 / 0.083 s | 880 | 32 / 9 MB |
| zstd -19 -T0 | 25,517,682 | 35.37% | 13.860 / 13.860 s | 5 | 0.118 / 0.118 s | 611 | 361 / 17 MB |
| 7-Zip (default, -mx5) | 23,856,956 | 33.07% | 16.310 / 16.310 s | 4 | 0.741 / 0.741 s | 97 | 402 / 104 MB |
| 7-Zip -mx9 | 23,603,602 | 32.72% | 17.819 / 17.819 s | 4 | 0.754 / 0.754 s | 96 | 798 / 104 MB |

</details>

<details>
<summary><b>Sounds and photographs as one TAR file</b>, 50 MB</summary>

The same files as above.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/own/media-tar-dark.svg">
  <img alt="Sounds and photographs as one TAR file. The table below has the numbers." src="images/own/media-tar-light.svg">
</picture>

| | size | of original | pack: best / middle | MB/s | unpack: best / middle | MB/s | memory pack / unpack |
|---|---:|---:|---:|---:|---:|---:|---:|
| Furl -1 | 30,422,691 | 60.97% | 0.065 / 0.067 s | 768 | 0.054 / 0.055 s | 924 | 142 / 122 MB |
| **Furl -2** (default) | 30,312,792 | 60.75% | 0.075 / 0.077 s | 665 | 0.055 / 0.057 s | 907 | 132 / 126 MB |
| Furl -3 | 23,276,993 | 46.65% | 0.523 / 0.528 s | 95 | 0.296 / 0.299 s | 169 | 308 / 187 MB |
| Furl -4 | 23,267,111 | 46.63% | 0.518 / 0.527 s | 96 | 0.292 / 0.297 s | 171 | 306 / 186 MB |
| zstd (default, -3) | 41,576,626 | 83.32% | 0.079 / 0.087 s | 632 | 0.047 / 0.049 s | 1,062 | 105 / 11 MB |
| zstd -T0 | 41,576,626 | 83.32% | 0.064 / 0.065 s | 780 | 0.047 / 0.048 s | 1,062 | 107 / 11 MB |
| zstd -1 | 42,045,933 | 84.26% | 0.040 / 0.041 s | 1,247 | 0.044 / 0.044 s | 1,134 | 35 / 9 MB |
| zstd -19 -T0 | 39,444,821 | 79.05% | 8.051 / 8.051 s | 6 | 0.072 / 0.072 s | 693 | 268 / 17 MB |
| 7-Zip (default, -mx5) | 35,894,897 | 71.93% | 4.440 / 4.440 s | 11 | 0.820 / 0.820 s | 61 | 400 / 94 MB |
| 7-Zip -mx9 | 35,877,977 | 71.90% | 4.818 / 4.818 s | 10 | 0.824 / 0.824 s | 61 | 531 / 94 MB |

</details>

<details>
<summary><b>Go's source code</b>, 127 MB, 11,476 files</summary>

With its tests; not used for choosing methods.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/own/go-dark.svg">
  <img alt="Go's source code. The table below has the numbers." src="images/own/go-light.svg">
</picture>

| | size | of original | pack: best / middle | MB/s | unpack: best / middle | MB/s | memory pack / unpack |
|---|---:|---:|---:|---:|---:|---:|---:|
| Furl -1 | 22,943,433 | 18.00% | 0.263 / 0.268 s | 485 | 2.931 / 3.144 s | 43 | 329 / 372 MB |
| **Furl -2** (default) | 19,383,872 | 15.20% | 0.671 / 0.680 s | 190 | 3.048 / 3.199 s | 42 | 702 / 452 MB |
| Furl -3 | 19,266,953 | 15.11% | 0.904 / 0.905 s | 141 | 3.019 / 3.094 s | 42 | 709 / 505 MB |
| Furl -4 | 16,611,078 | 13.03% | 2.464 / 2.473 s | 52 | 2.910 / 2.915 s | 44 | 737 / 314 MB |
| tar + zstd (default, -3) | 27,920,237 | 21.90% | 1.183 / 1.206 s | 108 | 5.359 / 5.689 s | 24 | 79 / 16 MB |
| tar + zstd -T0 | 27,920,237 | 21.90% | 1.173 / 1.189 s | 109 | 5.087 / 5.286 s | 25 | 147 / 16 MB |
| tar + zstd -1 | 31,096,569 | 24.39% | 1.154 / 1.168 s | 110 | 5.168 / 5.440 s | 25 | 32 / 15 MB |
| tar + zstd -19 -T0 | 21,971,509 | 17.23% | 13.383 / 13.383 s | 10 | 5.392 / 5.392 s | 24 | 599 / 23 MB |
| 7-Zip (default, -mx5) | 20,836,872 | 16.34% | 19.408 / 19.408 s | 7 | 10.511 / 10.511 s | 12 | 410 / 158 MB |
| 7-Zip -mx9 | 19,958,378 | 15.65% | 24.315 / 24.315 s | 5 | 10.399 / 10.399 s | 12 | 1,305 / 157 MB |

</details>

<details>
<summary><b>Other packages</b>, 140 MB, 315 files</summary>

For .NET, Java and Rust; not used for choosing methods.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/own/packages2-dark.svg">
  <img alt="Other packages. The table below has the numbers." src="images/own/packages2-light.svg">
</picture>

| | size | of original | pack: best / middle | MB/s | unpack: best / middle | MB/s | memory pack / unpack |
|---|---:|---:|---:|---:|---:|---:|---:|
| Furl -1 | 107,778,606 | 76.99% | 0.137 / 0.141 s | 1,022 | 0.121 / 0.124 s | 1,157 | 396 / 303 MB |
| **Furl -2** (default) | 103,575,541 | 73.98% | 0.261 / 0.263 s | 536 | 0.159 / 0.165 s | 880 | 586 / 439 MB |
| Furl -3 | 62,780,701 | 44.84% | 3.129 / 3.137 s | 45 | 0.981 / 0.986 s | 143 | 1,461 / 1,060 MB |
| Furl -4 | 55,753,049 | 39.82% | 6.048 / 6.068 s | 23 | 3.469 / 3.499 s | 40 | 1,594 / 751 MB |
| tar + zstd (default, -3) | 108,571,751 | 77.55% | 0.230 / 0.231 s | 609 | 0.337 / 0.340 s | 415 | 102 / 16 MB |
| tar + zstd -T0 | 108,571,751 | 77.55% | 0.245 / 0.253 s | 571 | 0.330 / 0.342 s | 424 | 169 / 16 MB |
| tar + zstd -1 | 110,281,474 | 78.77% | 0.204 / 0.213 s | 686 | 0.323 / 0.329 s | 433 | 34 / 15 MB |
| tar + zstd -19 -T0 | 105,608,913 | 75.44% | 12.174 / 12.174 s | 11 | 0.337 / 0.337 s | 415 | 685 / 22 MB |
| 7-Zip (default, -mx5) | 104,530,301 | 74.67% | 12.696 / 12.696 s | 11 | 1.301 / 1.301 s | 108 | 664 / 253 MB |
| 7-Zip -mx9 | 104,334,676 | 74.53% | 12.726 / 12.726 s | 11 | 1.396 / 1.396 s | 100 | 1,543 / 252 MB |

</details>

<details>
<summary><b>Other photographs</b>, 39 MB, 199 files</summary>

JPEG; not used for choosing methods.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/own/photos2-dark.svg">
  <img alt="Other photographs. The table below has the numbers." src="images/own/photos2-light.svg">
</picture>

| | size | of original | pack: best / middle | MB/s | unpack: best / middle | MB/s | memory pack / unpack |
|---|---:|---:|---:|---:|---:|---:|---:|
| Furl -1 | 37,928,728 | 97.04% | 0.059 / 0.060 s | 662 | 0.082 / 0.087 s | 477 | 177 / 116 MB |
| **Furl -2** (default) | 37,875,244 | 96.90% | 0.074 / 0.076 s | 528 | 0.082 / 0.085 s | 477 | 176 / 124 MB |
| Furl -3 | 30,115,815 | 77.05% | 0.556 / 0.556 s | 70 | 0.372 / 0.374 s | 105 | 224 / 163 MB |
| Furl -4 | 30,112,282 | 77.04% | 0.550 / 0.555 s | 71 | 0.358 / 0.361 s | 109 | 226 / 162 MB |
| tar + zstd (default, -3) | 38,281,310 | 97.94% | 0.095 / 0.099 s | 411 | 0.156 / 0.158 s | 251 | 81 / 16 MB |
| tar + zstd -T0 | 38,281,310 | 97.94% | 0.097 / 0.104 s | 403 | 0.144 / 0.150 s | 271 | 82 / 16 MB |
| tar + zstd -1 | 38,527,072 | 98.57% | 0.075 / 0.077 s | 521 | 0.146 / 0.154 s | 268 | 33 / 15 MB |
| tar + zstd -19 -T0 | 37,933,739 | 97.05% | 7.259 / 7.259 s | 5 | 0.144 / 0.144 s | 271 | 262 / 22 MB |
| 7-Zip (default, -mx5) | 37,976,820 | 97.16% | 2.624 / 2.624 s | 15 | 0.614 / 0.614 s | 64 | 389 / 85 MB |
| 7-Zip -mx9 | 37,975,134 | 97.16% | 2.581 / 2.581 s | 15 | 0.606 / 0.606 s | 64 | 434 / 85 MB |

</details>

<details>
<summary><b>Sounds of games and programs</b>, 60 MB, 196 files</summary>

WAV files; not used for choosing methods.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/own/everyday-wav-dark.svg">
  <img alt="Sounds of games and programs. The table below has the numbers." src="images/own/everyday-wav-light.svg">
</picture>

| | size | of original | pack: best / middle | MB/s | unpack: best / middle | MB/s | memory pack / unpack |
|---|---:|---:|---:|---:|---:|---:|---:|
| Furl -1 | 25,424,851 | 42.14% | 0.108 / 0.111 s | 559 | 0.108 / 0.116 s | 559 | 197 / 97 MB |
| **Furl -2** (default) | 25,396,379 | 42.09% | 0.122 / 0.124 s | 495 | 0.105 / 0.106 s | 575 | 215 / 99 MB |
| Furl -3 | 25,330,533 | 41.98% | 0.445 / 0.463 s | 136 | 0.133 / 0.134 s | 454 | 205 / 95 MB |
| Furl -4 | 25,324,905 | 41.97% | 0.997 / 1.000 s | 61 | 0.212 / 0.214 s | 285 | 207 / 100 MB |
| tar + zstd (default, -3) | 46,351,648 | 76.82% | 0.124 / 0.126 s | 487 | 0.192 / 0.208 s | 314 | 98 / 16 MB |
| tar + zstd -T0 | 46,351,648 | 76.82% | 0.118 / 0.125 s | 511 | 0.180 / 0.187 s | 335 | 100 / 16 MB |
| tar + zstd -1 | 46,946,576 | 77.81% | 0.100 / 0.103 s | 603 | 0.175 / 0.184 s | 345 | 34 / 15 MB |
| tar + zstd -19 -T0 | 41,474,348 | 68.74% | 7.697 / 7.697 s | 8 | 0.177 / 0.177 s | 341 | 287 / 22 MB |
| 7-Zip (default, -mx5) | 33,960,940 | 56.29% | 6.564 / 6.564 s | 9 | 1.119 / 1.119 s | 54 | 329 / 48 MB |
| 7-Zip -mx9 | 33,956,340 | 56.28% | 6.698 / 6.698 s | 9 | 1.120 / 1.120 s | 54 | 329 / 48 MB |

</details>

<details>
<summary><b>Another project in Rust</b>, 3.7 GB, 6,027 files</summary>

Not used for choosing methods. 7-Zip Ultra ran with 12 threads.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/own/bigfolder2-dark.svg">
  <img alt="Another project in Rust. The table below has the numbers." src="images/own/bigfolder2-light.svg">
</picture>

| | size | of original | pack: best / middle | MB/s | unpack: best / middle | MB/s | memory pack / unpack |
|---|---:|---:|---:|---:|---:|---:|---:|
| Furl -1 | 841,747,750 | 22.70% | 2.705 / 5.732 s | 1,371 | 3.963 / 4.177 s | 936 | 1,305 / 809 MB |
| **Furl -2** (default) | 547,262,780 | 14.76% | 9.691 / 9.711 s | 383 | 5.230 / 5.237 s | 709 | 1,249 / 1,435 MB |
| Furl -3 | 534,892,349 | 14.43% | 17.608 / 17.608 s | 211 | 5.086 / 5.086 s | 729 | 2,136 / 1,491 MB |
| Furl -4 | 495,868,334 | 13.37% | 42.060 / 42.060 s | 88 | 24.738 / 24.738 s | 150 | 2,573 / 1,354 MB |
| tar + zstd (default, -3) | 985,338,137 | 26.57% | 5.888 / 5.894 s | 630 | 11.072 / 11.226 s | 335 | 99 / 16 MB |
| tar + zstd -T0 | 985,338,137 | 26.57% | 5.791 / 5.852 s | 640 | 10.212 / 10.322 s | 363 | 162 / 17 MB |
| tar + zstd -1 | 1,116,111,519 | 30.10% | 5.508 / 5.541 s | 673 | 10.752 / 11.165 s | 345 | 36 / 15 MB |
| tar + zstd -19 -T0 | 740,616,665 | 19.97% | 115.931 / 115.931 s | 32 | 10.704 / 10.704 s | 346 | 1,702 / 23 MB |
| 7-Zip (default, -mx5) | 584,348,710 | 15.76% | 83.789 / 83.789 s | 44 | 14.654 / 14.654 s | 253 | 6,071 / 3,744 MB |
| 7-Zip -mx9 | 538,569,848 | 14.53% | 177.072 / 177.072 s | 21 | 15.711 / 15.711 s | 236 | 16,488 / 3,928 MB |

</details>

<details>
<summary><b>173 kinds of files in one folder</b>, 279 MB, 3,444 files</summary>

We use these to find out where Furl can get better.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/own/wide-dark.svg">
  <img alt="173 kinds of files in one folder. The table below has the numbers." src="images/own/wide-light.svg">
</picture>

| | size | of original | pack: best / middle | MB/s | unpack: best / middle | MB/s | memory pack / unpack |
|---|---:|---:|---:|---:|---:|---:|---:|
| Furl -1 | 122,598,478 | 43.97% | 0.319 / 0.322 s | 874 | 0.683 / 0.716 s | 408 | 579 / 435 MB |
| **Furl -2** (default) | 111,113,347 | 39.85% | 0.829 / 0.844 s | 336 | 0.807 / 0.920 s | 345 | 1,020 / 743 MB |
| Furl -3 | 102,151,041 | 36.64% | 2.892 / 2.991 s | 96 | 0.987 / 0.994 s | 282 | 1,020 / 996 MB |
| Furl -4 | 98,062,617 | 35.17% | 6.698 / 6.773 s | 42 | 3.127 / 3.165 s | 89 | 1,421 / 738 MB |
| tar + zstd (default, -3) | 134,703,832 | 48.31% | 0.687 / 0.709 s | 406 | 1.974 / 2.086 s | 141 | 95 / 16 MB |
| tar + zstd -T0 | 134,703,832 | 48.31% | 0.693 / 0.708 s | 402 | 1.830 / 2.097 s | 152 | 165 / 16 MB |
| tar + zstd -1 | 144,777,916 | 51.93% | 0.626 / 0.648 s | 445 | 1.961 / 2.147 s | 142 | 37 / 15 MB |
| tar + zstd -19 -T0 | 123,859,319 | 44.43% | 11.731 / 11.731 s | 24 | 2.012 / 2.012 s | 139 | 1,186 / 23 MB |
| 7-Zip (default, -mx5) | 118,378,816 | 42.46% | 14.142 / 14.142 s | 20 | 3.871 / 3.871 s | 72 | 1,059 / 374 MB |
| 7-Zip -mx9 | 115,500,207 | 41.43% | 31.700 / 31.700 s | 9 | 4.719 / 4.719 s | 59 | 2,685 / 371 MB |

</details>

<details>
<summary><b>166 kinds of files in one folder</b>, 246 MB, 2,859 files</summary>

The same kinds, but other files. Not used for choosing methods.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/own/blind-dark.svg">
  <img alt="166 kinds of files in one folder. The table below has the numbers." src="images/own/blind-light.svg">
</picture>

| | size | of original | pack: best / middle | MB/s | unpack: best / middle | MB/s | memory pack / unpack |
|---|---:|---:|---:|---:|---:|---:|---:|
| Furl -1 | 116,867,650 | 47.42% | 0.291 / 0.297 s | 847 | 0.647 / 0.781 s | 381 | 542 / 376 MB |
| **Furl -2** (default) | 106,968,102 | 43.41% | 0.770 / 0.773 s | 320 | 0.645 / 0.752 s | 382 | 1,022 / 684 MB |
| Furl -3 | 99,054,751 | 40.19% | 3.014 / 3.027 s | 82 | 0.936 / 0.937 s | 263 | 974 / 836 MB |
| Furl -4 | 95,016,326 | 38.56% | 5.715 / 5.834 s | 43 | 3.678 / 3.722 s | 67 | 1,232 / 638 MB |
| tar + zstd (default, -3) | 128,155,018 | 52.00% | 0.609 / 0.620 s | 405 | 1.602 / 1.723 s | 154 | 98 / 16 MB |
| tar + zstd -T0 | 128,155,018 | 52.00% | 0.635 / 0.643 s | 388 | 1.542 / 1.760 s | 160 | 165 / 16 MB |
| tar + zstd -1 | 135,214,391 | 54.87% | 0.568 / 0.569 s | 434 | 1.484 / 1.613 s | 166 | 36 / 15 MB |
| tar + zstd -19 -T0 | 119,411,227 | 48.46% | 10.495 / 10.495 s | 23 | 1.669 / 1.669 s | 148 | 1,064 / 23 MB |
| 7-Zip (default, -mx5) | 114,681,532 | 46.54% | 12.714 / 12.714 s | 19 | 3.719 / 3.719 s | 66 | 1,022 / 337 MB |
| 7-Zip -mx9 | 111,757,844 | 45.35% | 25.264 / 25.264 s | 10 | 4.238 / 4.238 s | 58 | 2,280 / 334 MB |

</details>
<!-- end -->

<details>
<summary><b>One thread and four</b></summary>

Four of the public datasets.

<!-- evidence: graph-threads-pack-sets -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/threads-pack-sets-dark.svg">
  <img alt="Packing with few threads, set by set. Wikipedia as text; Furl Balanced: 1 thread 1.81 s, 4 threads 0.51 s, all 24 0.21 s; zstd: 1 thread 0.50 s, 4 threads 0.16 s, all 24 0.16 s; 7-Zip Ultra: 1 thread 70.9 s, 4 threads 52.4 s, all 24 52.2 s; A program with its libraries; Furl Balanced: 1 thread 4.11 s, 4 threads 1.17 s, all 24 0.43 s; zstd: 1 thread 0.69 s, 4 threads 0.36 s, all 24 0.39 s; 7-Zip Ultra: 1 thread 52.2 s, 4 threads 30.2 s, all 24 30.1 s; A system, Ubuntu; Furl Balanced: 1 thread 1.54 s, 4 threads 0.43 s, all 24 0.15 s; zstd: 1 thread 0.29 s, 4 threads 0.11 s, all 24 0.10 s; 7-Zip Ultra: 1 thread 25.9 s, 4 threads 14.5 s, all 24 14.5 s; A large table of numbers; Furl Balanced: 1 thread 1.91 s, 4 threads 0.62 s, all 24 0.41 s; zstd: 1 thread 0.21 s, 4 threads 0.13 s, all 24 0.14 s; 7-Zip Ultra: 1 thread 25.2 s, 4 threads 19.5 s, all 24 19.5 s" src="images/threads-pack-sets-light.svg">
</picture>
<!-- end -->

<!-- evidence: graph-threads-unpack-sets -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/threads-unpack-sets-dark.svg">
  <img alt="Unpacking with few threads, set by set. Wikipedia as text; Furl Balanced: 1 thread 1.20 s, 4 threads 0.34 s, all 24 0.11 s; zstd: 1 thread 0.13 s, 4 threads 0.13 s, all 24 0.12 s; 7-Zip Ultra: 1 thread 0.83 s, 4 threads 0.81 s, all 24 0.80 s; A program with its libraries; Furl Balanced: 1 thread 2.44 s, 4 threads 0.77 s, all 24 0.35 s; zstd: 1 thread 0.61 s, 4 threads 0.62 s, all 24 0.64 s; 7-Zip Ultra: 1 thread 1.65 s, 4 threads 1.92 s, all 24 1.92 s; A system, Ubuntu; Furl Balanced: 1 thread 0.80 s, 4 threads 0.23 s, all 24 0.09 s; zstd: 1 thread 0.09 s, 4 threads 0.09 s, all 24 0.09 s; 7-Zip Ultra: 1 thread 0.67 s, 4 threads 0.64 s, all 24 0.64 s; A large table of numbers; Furl Balanced: 1 thread 0.65 s, 4 threads 0.18 s, all 24 0.07 s; zstd: 1 thread 0.12 s, 4 threads 0.12 s, all 24 0.12 s; 7-Zip Ultra: 1 thread 0.40 s, 4 threads 0.40 s, all 24 0.39 s" src="images/threads-unpack-sets-light.svg">
</picture>
<!-- end -->

Best run, in seconds:

<!-- evidence: threads -->
| | Threads | Pack: Balanced | zstd | 7-Zip Ultra | Unpack: Balanced | zstd | 7-Zip Ultra |
|---|---:|---:|---:|---:|---:|---:|---:|
| enwik8 | 1 | 1.81 | 0.50 | 70.90 | 1.20 | 0.13 | 0.83 |
| enwik8 | 4 | 0.51 | 0.16 | 52.35 | 0.34 | 0.13 | 0.81 |
| vlc-3.0.21 | 1 | 4.11 | 0.69 | 52.20 | 2.44 | 0.61 | 1.65 |
| vlc-3.0.21 | 4 | 1.17 | 0.36 | 30.22 | 0.77 | 0.62 | 1.92 |
| ubuntu-24.04.3.tar | 1 | 1.54 | 0.29 | 25.89 | 0.80 | 0.09 | 0.67 |
| ubuntu-24.04.3.tar | 4 | 0.43 | 0.11 | 14.45 | 0.23 | 0.09 | 0.64 |
| covertype | 1 | 1.91 | 0.21 | 25.17 | 0.65 | 0.12 | 0.40 |
| covertype | 4 | 0.62 | 0.13 | 19.49 | 0.18 | 0.12 | 0.40 |
<!-- end -->

</details>

<details>
<summary><b>8, 12 and 16 cores</b></summary>

How long Balanced takes to compress / extract, compared with zstd. Below 1.00, Furl is faster. All of this was measured with older versions, and 8 and 16 cores on a different PC (Ryzen 9 5950X), so it only shows the trend.

<!-- evidence: graph-cores-pack -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/cores-pack-dark.svg">
  <img alt="Packing on 8, 12 and 16 cores. Python's source code: 8 cores +40%, 12 cores +19%, 16 cores −9%; Windows programs: 8 cores +22%, 12 cores +4%, 16 cores −28%; Sounds and photographs: 8 cores −12%, 12 cores −24%, 16 cores −51%; Packages: 8 cores +67%, 12 cores +32%, 16 cores −2%; The large folder: 8 cores +69%, 12 cores +34%, 16 cores −41%; Silesia: 8 cores +42%, 12 cores +4%, 16 cores −1%; Source code, one tar file: 8 cores +62%, 12 cores +38%, 16 cores +5%; Programs, one tar file: 8 cores +28%, 12 cores +11%, 16 cores −21%; Media, one tar file: 8 cores +12%, 12 cores −3%, 16 cores −28%" src="images/cores-pack-light.svg">
</picture>
<!-- end -->

<!-- evidence: graph-cores-unpack -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/cores-unpack-dark.svg">
  <img alt="Unpacking on 8, 12 and 16 cores. Python's source code: 8 cores −62%, 12 cores −54%, 16 cores −53%; Windows programs: 8 cores +27%, 12 cores −2%, 16 cores −51%; Sounds and photographs: 8 cores −22%, 12 cores −40%, 16 cores −64%; Packages: 8 cores −10%, 12 cores −38%, 16 cores −56%; The large folder: 8 cores −33%, 12 cores −67%, 16 cores −76%; Silesia: 8 cores +12%, 12 cores −16%, 16 cores −22%; Source code, one tar file: 8 cores +34%, 12 cores −3%, 16 cores −6%; Programs, one tar file: 8 cores +18%, 12 cores −8%, 16 cores −20%; Media, one tar file: 8 cores +42%, 12 cores +15%, 16 cores −8%" src="images/cores-unpack-light.svg">
</picture>
<!-- end -->

| | 8 cores | 12 cores | 16 cores |
|---|---:|---:|---:|
| Python's source code | 1.40 / 0.38 | 1.19 / 0.46 | 0.91 / 0.47 |
| Windows programs | 1.22 / 1.27 | 1.04 / 0.98 | 0.72 / 0.49 |
| Sounds and photographs | 0.88 / 0.78 | 0.76 / 0.60 | 0.49 / 0.36 |
| Packages | 1.67 / 0.90 | 1.32 / 0.62 | 0.98 / 0.44 |
| The large folder | 1.69 / 0.67 | 1.34 / 0.33 | 0.59 / 0.24 |
| Silesia | 1.42 / 1.12 | 1.04 / 0.84 | 0.99 / 0.78 |
| Source code, one tar file | 1.62 / 1.34 | 1.38 / 0.97 | 1.05 / 0.94 |
| Programs, one tar file | 1.28 / 1.18 | 1.11 / 0.92 | 0.79 / 0.80 |
| Media, one tar file | 1.12 / 1.42 | 0.97 / 1.15 | 0.72 / 0.92 |

</details>

<details>
<summary><b>ZIP, 7z and TAR made by Furl</b></summary>

The Silesia files (212 MB), best of three runs with version 1.5.

<!-- evidence: graph-formats -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/formats-dark.svg">
  <img alt="ZIP, 7z and TAR made by Furl. ZIP; Furl Fast: size 75.9 MB, time to pack 0.41 s, time to test 0.15 s; Furl Balanced: size 68.3 MB, time to pack 0.73 s, time to test 0.15 s; Furl Maximum: size 67.7 MB, time to pack 1.40 s, time to test 0.14 s; 7-Zip -mx1: size 70.3 MB, time to pack 0.86 s, time to test 0.84 s; 7-Zip -mx5: size 65.6 MB, time to pack 4.27 s, time to test 0.81 s; 7-Zip -mx9: size 64.7 MB, time to pack 29.2 s, time to test 0.81 s; 7z; Furl Fast: size 58.8 MB, time to pack 1.55 s, time to test 0.18 s; Furl Balanced: size 49.6 MB, time to pack 9.50 s, time to test 0.24 s; Furl Maximum: size 48.8 MB, time to pack 33.5 s, time to test 0.59 s; 7-Zip -mx1: size 59.1 MB, time to pack 0.62 s, time to test 0.17 s; 7-Zip -mx5: size 49.6 MB, time to pack 22.8 s, time to test 0.96 s; 7-Zip -mx9: size 48.7 MB, time to pack 49.2 s, time to test 1.45 s; TAR.GZ; Furl Fast: size 76.0 MB, time to pack 0.45 s, time to test 0.97 s; Furl Balanced: size 68.3 MB, time to pack 0.78 s, time to test 0.91 s; Furl Maximum: size 67.7 MB, time to pack 1.50 s, time to test 0.90 s; TAR.XZ; Furl Fast: size 58.8 MB, time to pack 1.41 s, time to test 0.36 s; Furl Balanced: size 49.7 MB, time to pack 9.47 s, time to test 0.48 s; Furl Maximum: size 48.8 MB, time to pack 33.4 s, time to test 1.19 s; TAR.ZST; Furl Fast: size 66.2 MB, time to pack 0.21 s, time to test 0.48 s; Furl Balanced: size 59.2 MB, time to pack 0.80 s, time to test 0.45 s; Furl Maximum: size 54.2 MB, time to pack 13.5 s, time to test 0.45 s; TAR.BZ2; Furl Fast: size 60.5 MB, time to pack 1.08 s, time to test 3.33 s; Furl Balanced: size 54.6 MB, time to pack 1.34 s, time to test 4.32 s; Furl Maximum: size 54.6 MB, time to pack 1.35 s, time to test 4.31 s" src="images/formats-light.svg">
</picture>
<!-- end -->

| | size | pack | MB/s | test | MB/s |
|---|---:|---:|---:|---:|---:|
| ZIP, Furl fast | 75,939,867 | 0.41 s | 522 | 0.15 s | 1,404 |
| ZIP, Furl balanced | 68,279,371 | 0.73 s | 291 | 0.15 s | 1,441 |
| ZIP, Furl maximum | 67,718,452 | 1.40 s | 151 | 0.14 s | 1,499 |
| 7z, Furl fast | 58,798,259 | 1.55 s | 137 | 0.18 s | 1,157 |
| 7z, Furl balanced | 49,639,402 | 9.50 s | 22 | 0.24 s | 886 |
| 7z, Furl maximum | 48,848,201 | 33.54 s | 6 | 0.59 s | 360 |
| TAR.GZ, Furl fast | 75,955,756 | 0.45 s | 466 | 0.97 s | 219 |
| TAR.GZ, Furl balanced | 68,306,735 | 0.78 s | 271 | 0.91 s | 232 |
| TAR.GZ, Furl maximum | 67,745,306 | 1.50 s | 141 | 0.90 s | 235 |
| TAR.XZ, Furl fast | 58,801,268 | 1.41 s | 150 | 0.36 s | 588 |
| TAR.XZ, Furl balanced | 49,654,880 | 9.47 s | 22 | 0.48 s | 446 |
| TAR.XZ, Furl maximum | 48,844,136 | 33.43 s | 6 | 1.19 s | 178 |
| TAR.ZST, Furl fast | 66,217,119 | 0.21 s | 1,027 | 0.48 s | 437 |
| TAR.ZST, Furl balanced | 59,184,716 | 0.80 s | 264 | 0.45 s | 467 |
| TAR.ZST, Furl maximum | 54,235,916 | 13.51 s | 16 | 0.45 s | 466 |
| TAR.BZ2, Furl fast | 60,532,010 | 1.08 s | 197 | 3.33 s | 64 |
| TAR.BZ2, Furl balanced | 54,614,113 | 1.34 s | 159 | 4.32 s | 49 |
| TAR.BZ2, Furl maximum | 54,614,113 | 1.35 s | 157 | 4.31 s | 49 |
| ZIP, 7-Zip -mx1 | 70,252,349 | 0.86 s | 248 | 0.84 s | 252 |
| ZIP, 7-Zip -mx5 | 65,636,292 | 4.27 s | 50 | 0.81 s | 261 |
| ZIP, 7-Zip -mx9 | 64,727,105 | 29.17 s | 7 | 0.81 s | 262 |
| 7z, 7-Zip -mx1 | 59,126,532 | 0.62 s | 341 | 0.17 s | 1,261 |
| 7z, 7-Zip -mx5 | 49,597,369 | 22.83 s | 9 | 0.96 s | 220 |
| 7z, 7-Zip -mx9 | 48,688,198 | 49.17 s | 4 | 1.45 s | 147 |

</details>

## How we measured

- **PC:** Ryzen 9 3900X (12 cores, 24 threads), 32 GB DDR4-2133, SATA SSD, Windows 11. The virus scanner was off, and nobody was using the PC.
- **Ultra** was measured again after a late change. By then, the PC had 16 GB DDR4-3200, which makes Furl about 6% faster. So the times for Ultra are a little better than they would be next to the others. The sizes don't depend on the PC.
- **Times** cover each program from start to finish, with the files already in the system's cache. The programs took turns. Fast ones ran five to nine times, slower ones one to four times.
- **Settings:** 7-Zip Ultra is `-mx9`. Everything else runs with its defaults. zstd only handles single files, so folders go through the `tar.exe` that comes with Windows, which is how people use it.
- **Averages:** we use the geometric mean of the ratios, so each dataset has the same weight, however large it is.

## Run the benchmarks yourself

The [public datasets](BENCHMARKS-PUBLIC.md#do-it-yourself) take two commands. To measure your own files:

```
python bench/compare.py -n 5 --furl furl.exe --zstd zstd.exe D:\Some\folder
```
