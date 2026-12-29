# Benchmarks

Furl 1.5.6 against 7-Zip 26.06 and zstd 1.5.7, measured on 28 December 2026 with `bench/compare.py`. `bench/chart.py` draws the chart in the README from the same numbers and writes
the tables here; they are in `docs/benchmarks.json`.

Up to version 1.5.5 the numbers came from another PC, with 16 cores instead of 12. [What the number of cores means](#the-number-of-cores) has both.

## In short

- **Balanced** (`-2`, the default level) is meant to be smaller than 7-Zip at its strongest setting and no slower than zstd at its default, in both directions. It is smaller on eight of the nine sets here: Python's source code by 10 %, Silesia by 1, Windows programs by 3, sounds and photographs by 11,
  packages by 4 and the large folder by 17 %, and packing is 19 to 160 times as quick. Against zstd, whose archives are 8 to 114 % larger, it depends. To unpack takes four to nine tenths of the time of zstd, but as long for source code in a tar file and 13 % longer for media in one. To pack takes a quarter
  less time for media, about as long for programs, 8 % longer for the source code, 15 for Silesia, and 27 to 29 % longer for the packages and the large folder. With 16 cores it was no slower than zstd on eight of the nine.
- **Not for source code in a single tar file.** That comes out 10 % larger than with 7-Zip and takes 40 % longer to pack than with zstd. As a folder it is smaller than with 7-Zip, and at Maximum it is that as a tar file as well, by 11 %.
- **Files that are packed already.** Balanced opens the streams in them that are worth their time. It gets 15 % out of the packages in 0.5 seconds; zstd gets 9 in 0.4, and 7-Zip 12 in 24. Maximum opens all of them: 58 %, in 6 seconds.
- **Large folders whose files have much in common.** 5.9 GB of what a compiler leaves behind come out 28 % smaller than with 7-Zip at its default and 17 % smaller than at its strongest setting, in 12 seconds instead of two and four minutes. Maximum gets another 3 %.
- **Maximum** (`-3`) is 11 to 52 % smaller than 7-Zip's strongest setting on all of them, and 4 to 39 times as quick to pack.
- **Fast** (`-1`) is smaller than zstd at its default on all of them, by 2 to 34 %. It packs 1.1 to 3.6 times as fast, and unpacks 1.4 to 3.9 times as fast, but for media in a tar file, which take a tenth longer.
- **Where zstd stays ahead.** Its quickest setting (`-1`) packs single files in half of the time that Balanced takes, for archives that are 30 to 80 % larger. With all threads (`-T0`), its default level takes half to nine tenths of that time for single files.
  And it needs far less memory.

## Conditions

- Ryzen 9 3900X (12 cores, 24 threads), 32 GB DDR4-2133, SATA SSD, Windows 11 build 26300, on-access virus scanning off.
- Nobody used the PC. Every set waited until all other programs together had needed less than one and a half cores for a minute and a half. The tools take turns, and best and middle runs are close to each other.
- Times are for the whole program, from its start to its end, best and middle of all runs. Inputs are in the system's file cache, archives are written to the same disk. Everything
  unpacked is compared with the original.
- All programs ran a little above normal priority, with normal priority for the disk.
- zstd only knows single files. For folders it is connected to the `tar.exe` of Windows by a pipe, `tar | zstd` and `zstd | tar`, which is how it is used for them. Tar reads and writes one
  file after the other, and with a virus scanner, which looks at each of them, it would lose more.
- zstd's defaults are level 3 and up to 4 threads; `-T0` means all of them. 7-Zip and Furl use all threads by default.
- `-1` and `-2` of Furl and the quick settings of zstd ran nine times, `-3` of Furl four times, zstd `-19` and 7-Zip once. For the large folder it was two runs, and one of `-3` and the slow ones. There 7-Zip had 12 threads
  at `-mx9`: with all 24 it needs more memory than the PC has.

## The number of cores

Furl uses all cores, zstd up to four threads unless somebody asks for more. So the more cores there are, the better Furl does. How long Balanced takes, as a part of the time of zstd at its default, to pack / to unpack; below 1.00 Furl is quicker:

| | 8 cores | 12 cores | 16 cores |
|---|---:|---:|---:|
| Python's source code | 1.40 / 0.38 | 1.08 / 0.42 | 0.91 / 0.47 |
| Windows programs | 1.22 / 1.27 | 1.01 / 0.84 | 0.72 / 0.49 |
| Sounds and photographs | 0.88 / 0.78 | 0.73 / 0.58 | 0.49 / 0.36 |
| Packages | 1.67 / 0.90 | 1.27 / 0.61 | 0.98 / 0.44 |
| The large folder | 1.69 / 0.67 | 1.29 / 0.38 | 0.59 / 0.24 |
| Silesia | 1.42 / 1.12 | 1.15 / 0.83 | 0.99 / 0.78 |
| Source code, one tar file | 1.62 / 1.34 | 1.40 / 1.00 | 1.05 / 0.94 |
| Programs, one tar file | 1.28 / 1.18 | 1.05 / 0.93 | 0.79 / 0.80 |
| Media, one tar file | 1.12 / 1.42 | 0.99 / 1.13 | 0.72 / 0.92 |

12 cores is the PC from above. 8 and 16 are half and all of a Ryzen 9 5950X, which differs in more than that: 8 cores with version 1.5.6 and all files in memory (a RAM disk), 16 cores with 1.5.0 on NVMe SSDs, while other programs were running. Archives are of the same size on all of them.

## Folders

### Python's source code

Nearly nine tenths of it are text. 5 MB are packed already (wheels, icons, pictures): Maximum opens all of them, Balanced what is worth its time.

<!-- numbers: py -->
**101,012,766 bytes in 4,498 files**

| | size | of original | pack: best / middle | MB/s | unpack: best / middle | MB/s | memory pack / unpack |
|---|---:|---:|---:|---:|---:|---:|---:|
| Furl -1 | 22,592,166 | 22.37 % | 0.162 / 0.165 s | 624 | 0.787 / 0.853 s | 128 | 266 / 289 MB |
| **Furl -2** (default) | 18,114,224 | 17.93 % | 0.638 / 0.647 s | 158 | 0.899 / 0.927 s | 112 | 732 / 414 MB |
| Furl -3 | 17,543,738 | 17.37 % | 0.990 / 0.993 s | 102 | 0.909 / 0.999 s | 111 | 943 / 581 MB |
| tar + zstd (default, -3) | 26,524,223 | 26.26 % | 0.589 / 0.602 s | 171 | 2.152 / 2.390 s | 47 | 82 / 16 MB |
| tar + zstd -T0 | 26,524,223 | 26.26 % | 0.588 / 0.605 s | 172 | 2.100 / 2.358 s | 48 | 127 / 16 MB |
| tar + zstd -1 | 28,484,886 | 28.20 % | 0.570 / 0.578 s | 177 | 2.085 / 2.405 s | 48 | 33 / 15 MB |
| tar + zstd -19 -T0 | 21,071,312 | 20.86 % | 14.200 / 14.200 s | 7 | 2.313 / 2.313 s | 44 | 480 / 23 MB |
| 7-Zip (default, -mx5) | 20,579,422 | 20.37 % | 18.423 / 18.423 s | 5 | 4.241 / 4.241 s | 24 | 405 / 130 MB |
| 7-Zip -mx9 | 20,021,495 | 19.82 % | 22.027 / 22.027 s | 5 | 4.219 / 4.219 s | 24 | 1,061 / 129 MB |
<!-- end -->

### Windows programs

<!-- numbers: x64 -->
**72,140,840 bytes in 7 files**

| | size | of original | pack: best / middle | MB/s | unpack: best / middle | MB/s | memory pack / unpack |
|---|---:|---:|---:|---:|---:|---:|---:|
| Furl -1 | 20,829,662 | 28.87 % | 0.114 / 0.117 s | 633 | 0.075 / 0.075 s | 962 | 302 / 249 MB |
| **Furl -2** (default) | 19,791,211 | 27.43 % | 0.145 / 0.149 s | 498 | 0.095 / 0.097 s | 759 | 316 / 326 MB |
| Furl -3 | 17,486,248 | 24.24 % | 0.510 / 0.530 s | 141 | 0.114 / 0.123 s | 633 | 669 / 352 MB |
| tar + zstd (default, -3) | 31,680,159 | 43.91 % | 0.143 / 0.149 s | 504 | 0.113 / 0.119 s | 638 | 99 / 16 MB |
| tar + zstd -T0 | 31,680,159 | 43.91 % | 0.146 / 0.149 s | 494 | 0.111 / 0.116 s | 650 | 111 / 16 MB |
| tar + zstd -1 | 35,558,240 | 49.29 % | 0.116 / 0.121 s | 622 | 0.104 / 0.112 s | 694 | 34 / 15 MB |
| tar + zstd -19 -T0 | 25,517,796 | 35.37 % | 14.178 / 14.178 s | 5 | 0.131 / 0.131 s | 551 | 368 / 22 MB |
| 7-Zip (default, -mx5) | 21,627,044 | 29.98 % | 15.896 / 15.896 s | 5 | 0.729 / 0.729 s | 99 | 404 / 102 MB |
| 7-Zip -mx9 | 20,496,194 | 28.41 % | 15.123 / 15.123 s | 5 | 0.674 / 0.674 s | 107 | 762 / 98 MB |
<!-- end -->

### Sounds and photographs

<!-- numbers: media -->
**49,878,984 bytes in 106 files**

| | size | of original | pack: best / middle | MB/s | unpack: best / middle | MB/s | memory pack / unpack |
|---|---:|---:|---:|---:|---:|---:|---:|
| Furl -1 | 30,254,214 | 60.66 % | 0.070 / 0.072 s | 713 | 0.074 / 0.077 s | 674 | 201 / 130 MB |
| **Furl -2** (default) | 30,228,212 | 60.60 % | 0.079 / 0.084 s | 631 | 0.072 / 0.074 s | 693 | 179 / 132 MB |
| Furl -3 | 23,274,969 | 46.66 % | 0.493 / 0.495 s | 101 | 0.306 / 0.321 s | 163 | 404 / 168 MB |
| tar + zstd (default, -3) | 41,580,732 | 83.36 % | 0.108 / 0.117 s | 462 | 0.125 / 0.129 s | 399 | 91 / 16 MB |
| tar + zstd -T0 | 41,580,732 | 83.36 % | 0.108 / 0.115 s | 462 | 0.121 / 0.128 s | 412 | 91 / 16 MB |
| tar + zstd -1 | 42,072,075 | 84.35 % | 0.079 / 0.086 s | 631 | 0.120 / 0.127 s | 416 | 34 / 15 MB |
| tar + zstd -19 -T0 | 39,439,685 | 79.07 % | 8.167 / 8.167 s | 6 | 0.140 / 0.140 s | 356 | 274 / 22 MB |
| 7-Zip (default, -mx5) | 33,872,487 | 67.91 % | 5.816 / 5.816 s | 9 | 0.868 / 0.868 s | 57 | 344 / 62 MB |
| 7-Zip -mx9 | 33,852,497 | 67.87 % | 6.069 / 6.069 s | 8 | 0.895 / 0.895 s | 56 | 344 / 62 MB |
<!-- end -->

## Files that are packed already

Packages from the public registries: 60 for .NET (nupkg), 119 for Java (jar) and 213 for Rust (crate). The first two are ZIP files, the last ones TAR files packed with GZIP. Maximum opens them, packs their
873 MB of contents, and makes the very same packages again when it unpacks. That takes time: it has to find out what zlib or another packer did with all of it. Balanced only opens the streams with the least content for a packed byte, up to 16 MB and an eighth of
the files' size.

<!-- numbers: packages -->
**259,973,188 bytes in 392 files**

| | size | of original | pack: best / middle | MB/s | unpack: best / middle | MB/s | memory pack / unpack |
|---|---:|---:|---:|---:|---:|---:|---:|
| Furl -1 | 231,835,747 | 89.18 % | 0.214 / 0.216 s | 1,215 | 0.173 / 0.190 s | 1,503 | 553 / 510 MB |
| **Furl -2** (default) | 219,811,383 | 84.55 % | 0.512 / 0.520 s | 508 | 0.327 / 0.335 s | 795 | 905 / 776 MB |
| Furl -3 | 110,073,912 | 42.34 % | 5.998 / 6.020 s | 43 | 2.027 / 2.061 s | 128 | 2,955 / 1,708 MB |
| tar + zstd (default, -3) | 236,523,062 | 90.98 % | 0.402 / 0.423 s | 647 | 0.539 / 0.610 s | 482 | 102 / 16 MB |
| tar + zstd -T0 | 236,523,062 | 90.98 % | 0.408 / 0.422 s | 637 | 0.541 / 0.611 s | 481 | 160 / 16 MB |
| tar + zstd -1 | 244,791,485 | 94.16 % | 0.367 / 0.382 s | 708 | 0.519 / 0.649 s | 501 | 34 / 15 MB |
| tar + zstd -19 -T0 | 228,584,719 | 87.93 % | 11.389 / 11.389 s | 23 | 0.548 / 0.548 s | 474 | 1,182 / 22 MB |
| 7-Zip (default, -mx5) | 228,484,887 | 87.89 % | 12.840 / 12.840 s | 20 | 2.197 / 2.197 s | 118 | 1,180 / 497 MB |
| 7-Zip -mx9 | 228,269,559 | 87.81 % | 23.975 / 23.975 s | 11 | 3.234 / 3.234 s | 80 | 2,623 / 496 MB |
<!-- end -->

## A large folder whose files have much in common

The folder of a Rust project with all that the compiler had left there: libraries, programs, debug information and caches, many of them twice or three times in different versions. Up to version 1.4 this was another folder,
with 7.3 GB.

<!-- numbers: bigfolder -->
**5,877,528,450 bytes in 10,061 files**

| | size | of original | pack: best / middle | MB/s | unpack: best / middle | MB/s | memory pack / unpack |
|---|---:|---:|---:|---:|---:|---:|---:|
| Furl -1 | 1,210,334,323 | 20.59 % | 3.014 / 3.179 s | 1,950 | 4.931 / 7.059 s | 1,192 | 2,098 / 1,483 MB |
| **Furl -2** (default) | 784,614,284 | 13.35 % | 12.002 / 12.017 s | 490 | 7.236 / 7.326 s | 812 | 1,953 / 2,847 MB |
| Furl -3 | 763,682,802 | 12.99 % | 22.255 / 22.255 s | 264 | 7.069 / 7.069 s | 831 | 3,660 / 2,633 MB |
| tar + zstd (default, -3) | 1,679,875,362 | 28.58 % | 9.288 / 9.289 s | 633 | 19.236 / 21.375 s | 306 | 105 / 16 MB |
| tar + zstd -T0 | 1,679,875,362 | 28.58 % | 8.993 / 9.030 s | 654 | 22.318 / 22.975 s | 263 | 174 / 16 MB |
| tar + zstd -1 | 1,882,642,992 | 32.03 % | 8.356 / 8.425 s | 703 | 21.014 / 21.563 s | 280 | 37 / 15 MB |
| tar + zstd -19 -T0 | 1,303,412,280 | 22.18 % | 187.402 / 187.402 s | 31 | 20.896 / 20.896 s | 281 | 1,723 / 23 MB |
| 7-Zip (default, -mx5) | 1,082,219,957 | 18.41 % | 117.201 / 117.201 s | 50 | 23.070 / 23.070 s | 255 | 6,189 / 3,938 MB |
| 7-Zip -mx9 | 947,484,462 | 16.12 % | 229.937 / 229.937 s | 26 | 25.954 / 25.954 s | 226 | 16,555 / 6,654 MB |
<!-- end -->

zstd can look farther back when told to: `-19 --long=31` makes 948,107,237 bytes of the tar file, in 314 s (measured with version 1.3.0 of Furl, on the PC with 16 cores).

## Single files

### Silesia, one tar file

<!-- numbers: silesia.tar -->
**211,948,032 bytes**

| | size | of original | pack: best / middle | MB/s | unpack: best / middle | MB/s | memory pack / unpack |
|---|---:|---:|---:|---:|---:|---:|---:|
| Furl -1 | 57,500,356 | 27.13 % | 0.143 / 0.146 s | 1,482 | 0.089 / 0.090 s | 2,381 | 214 / 282 MB |
| **Furl -2** (default) | 48,050,559 | 22.67 % | 0.294 / 0.298 s | 721 | 0.181 / 0.183 s | 1,171 | 476 / 471 MB |
| Furl -3 | 42,358,828 | 19.99 % | 1.213 / 1.224 s | 175 | 0.319 / 0.331 s | 664 | 1,420 / 931 MB |
| zstd (default, -3) | 66,218,492 | 31.24 % | 0.255 / 0.260 s | 831 | 0.218 / 0.218 s | 972 | 99 / 11 MB |
| zstd -T0 | 66,218,492 | 31.24 % | 0.155 / 0.159 s | 1,367 | 0.216 / 0.218 s | 981 | 192 / 11 MB |
| zstd -1 | 73,292,293 | 34.58 % | 0.143 / 0.144 s | 1,482 | 0.187 / 0.188 s | 1,133 | 35 / 9 MB |
| zstd -19 -T0 | 52,849,006 | 24.93 % | 19.436 / 19.436 s | 11 | 0.240 / 0.240 s | 883 | 868 / 17 MB |
| 7-Zip (default, -mx5) | 49,610,026 | 23.41 % | 23.016 / 23.016 s | 9 | 1.014 / 1.014 s | 209 | 953 / 270 MB |
| 7-Zip -mx9 | 48,690,074 | 22.97 % | 47.217 / 47.217 s | 4 | 1.547 / 1.547 s | 137 | 2,191 / 268 MB |
<!-- end -->

### The three folders from above as tar files

All programs get the same ones.

**Python's source code**

<!-- numbers: py.tar -->
**104,684,032 bytes**

| | size | of original | pack: best / middle | MB/s | unpack: best / middle | MB/s | memory pack / unpack |
|---|---:|---:|---:|---:|---:|---:|---:|
| Furl -1 | 24,701,818 | 23.60 % | 0.074 / 0.077 s | 1,415 | 0.045 / 0.048 s | 2,326 | 129 / 160 MB |
| **Furl -2** (default) | 22,093,101 | 21.10 % | 0.179 / 0.180 s | 585 | 0.098 / 0.102 s | 1,068 | 416 / 252 MB |
| Furl -3 | 17,844,320 | 17.05 % | 1.073 / 1.087 s | 98 | 0.199 / 0.209 s | 526 | 903 / 675 MB |
| zstd (default, -3) | 26,524,475 | 25.34 % | 0.128 / 0.133 s | 818 | 0.098 / 0.103 s | 1,068 | 87 / 11 MB |
| zstd -T0 | 26,524,475 | 25.34 % | 0.089 / 0.092 s | 1,176 | 0.100 / 0.103 s | 1,047 | 146 / 11 MB |
| zstd -1 | 28,483,538 | 27.21 % | 0.073 / 0.075 s | 1,434 | 0.088 / 0.091 s | 1,190 | 31 / 9 MB |
| zstd -19 -T0 | 21,076,456 | 20.13 % | 13.629 / 13.629 s | 8 | 0.112 / 0.112 s | 935 | 474 / 17 MB |
| 7-Zip (default, -mx5) | 20,655,666 | 19.73 % | 18.507 / 18.507 s | 6 | 0.648 / 0.648 s | 162 | 402 / 133 MB |
| 7-Zip -mx9 | 20,099,252 | 19.20 % | 22.607 / 22.607 s | 5 | 0.626 / 0.626 s | 167 | 1,091 / 133 MB |
<!-- end -->

**Windows programs**

<!-- numbers: x64.tar -->
**72,146,432 bytes**

| | size | of original | pack: best / middle | MB/s | unpack: best / middle | MB/s | memory pack / unpack |
|---|---:|---:|---:|---:|---:|---:|---:|
| Furl -1 | 20,918,540 | 28.99 % | 0.096 / 0.097 s | 752 | 0.064 / 0.065 s | 1,127 | 202 / 173 MB |
| **Furl -2** (default) | 19,856,956 | 27.52 % | 0.121 / 0.125 s | 596 | 0.084 / 0.084 s | 859 | 217 / 253 MB |
| Furl -3 | 17,486,338 | 24.24 % | 0.469 / 0.478 s | 154 | 0.106 / 0.110 s | 681 | 674 / 306 MB |
| zstd (default, -3) | 31,680,151 | 43.91 % | 0.115 / 0.119 s | 627 | 0.090 / 0.093 s | 802 | 96 / 11 MB |
| zstd -T0 | 31,680,151 | 43.91 % | 0.081 / 0.083 s | 891 | 0.090 / 0.093 s | 802 | 122 / 11 MB |
| zstd -1 | 35,558,194 | 49.29 % | 0.062 / 0.063 s | 1,164 | 0.081 / 0.084 s | 891 | 32 / 9 MB |
| zstd -19 -T0 | 25,517,682 | 35.37 % | 13.963 / 13.963 s | 5 | 0.121 / 0.121 s | 596 | 361 / 17 MB |
| 7-Zip (default, -mx5) | 23,856,956 | 33.07 % | 16.696 / 16.696 s | 4 | 0.807 / 0.807 s | 89 | 402 / 104 MB |
| 7-Zip -mx9 | 23,603,602 | 32.72 % | 17.948 / 17.948 s | 4 | 0.754 / 0.754 s | 96 | 798 / 104 MB |
<!-- end -->

**Sounds and photographs**

<!-- numbers: media.tar -->
**49,899,520 bytes**

| | size | of original | pack: best / middle | MB/s | unpack: best / middle | MB/s | memory pack / unpack |
|---|---:|---:|---:|---:|---:|---:|---:|
| Furl -1 | 30,422,691 | 60.97 % | 0.066 / 0.068 s | 756 | 0.052 / 0.054 s | 960 | 151 / 142 MB |
| **Furl -2** (default) | 30,339,424 | 60.80 % | 0.074 / 0.076 s | 674 | 0.053 / 0.054 s | 942 | 138 / 139 MB |
| Furl -3 | 23,277,348 | 46.65 % | 0.497 / 0.500 s | 100 | 0.297 / 0.299 s | 168 | 466 / 188 MB |
| zstd (default, -3) | 41,576,626 | 83.32 % | 0.075 / 0.079 s | 665 | 0.047 / 0.048 s | 1,062 | 98 / 11 MB |
| zstd -T0 | 41,576,626 | 83.32 % | 0.064 / 0.066 s | 780 | 0.046 / 0.048 s | 1,085 | 107 / 11 MB |
| zstd -1 | 42,045,933 | 84.26 % | 0.039 / 0.041 s | 1,279 | 0.043 / 0.044 s | 1,160 | 34 / 9 MB |
| zstd -19 -T0 | 39,444,821 | 79.05 % | 8.058 / 8.058 s | 6 | 0.072 / 0.072 s | 693 | 268 / 17 MB |
| 7-Zip (default, -mx5) | 35,894,897 | 71.93 % | 4.438 / 4.438 s | 11 | 0.822 / 0.822 s | 61 | 400 / 94 MB |
| 7-Zip -mx9 | 35,877,977 | 71.90 % | 4.788 / 4.788 s | 10 | 0.828 / 0.828 s | 60 | 531 / 94 MB |
<!-- end -->

## Everyday folders

Smaller collections of one kind of files each, taken from the software on this PC; sizes in bytes. The columns with a percentage say how
much smaller (or larger) Furl's archive is than that of 7-Zip at its strongest setting, the last two compare the times of `-2` with those of tar
and zstd at its default. Best of five runs.

| | files | bytes | Furl -1 | Furl -2 | Furl -3 | 7-Zip -mx9 | -2 | -3 | pack: Furl / zstd | unpack: Furl / zstd |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| C# and PowerShell | 559 | 6,174,090 | 791,891 | 686,708 | 679,533 | 720,505 | 4.7 % smaller | 5.7 % smaller | 0.10 / 0.14 s | 0.36 / 0.51 s |
| CSS | 363 | 10,039,343 | 394,987 | 321,902 | 318,438 | 329,521 | 2.3 % smaller | 3.4 % smaller | 0.09 / 0.07 s | 0.12 / 0.23 s |
| JavaScript | 1,022 | 30,153,455 | 6,701,726 | 5,536,178 | 5,502,824 | 5,520,559 | 0.3 % larger | 0.3 % smaller | 0.19 / 0.16 s | 0.30 / 0.49 s |
| Text and Markdown | 2,998 | 12,072,386 | 2,373,256 | 2,099,358 | 2,081,816 | 2,151,864 | 2.4 % smaller | 3.3 % smaller | 0.16 / 0.31 s | 0.64 / 1.28 s |
| JSON | 513 | 12,019,843 | 1,704,183 | 1,369,953 | 1,354,794 | 1,389,667 | 1.4 % smaller | 2.5 % smaller | 0.11 s | 0.23 s |
| HTML | 755 | 15,022,991 | 2,011,262 | 1,686,860 | 1,667,604 | 1,765,796 | 4.5 % smaller | 5.6 % smaller | 0.13 / 0.13 s | 0.23 / 0.44 s |
| XML | 178 | 21,171,105 | 1,455,507 | 1,063,384 | 1,063,432 | 1,177,906 | 9.7 % smaller | 9.7 % smaller | 0.10 / 0.06 s | 0.09 / 0.14 s |
| C headers | 3,306 | 59,766,132 | 5,246,177 | 4,231,669 | 4,187,345 | 4,467,548 | 5.3 % smaller | 6.3 % smaller | 0.23 / 0.42 s | 0.86 / 1.68 s |
| Python | 1,229 | 20,045,051 | 3,579,970 | 3,089,207 | 3,050,953 | 3,166,312 | 2.4 % smaller | 3.6 % smaller | 0.15 / 0.16 s | 0.26 / 0.59 s |
| SVG | 1,030 | 6,000,020 | 1,535,727 | 1,326,081 | 1,313,260 | 1,318,530 | 0.6 % larger | 0.4 % smaller | 0.11 / 0.13 s | 0.27 / 0.48 s |
| Libraries (DLL) | 31 | 43,402,360 | 9,828,418 | 8,816,124 | 7,612,257 | 9,054,606 | 2.6 % smaller | 15.9 % smaller | 0.11 / 0.10 s | 0.07 / 0.09 s |

All together, `-2` is 2.7 % smaller than 7-Zip and `-3` 7.2 %. The `tar.exe` of Windows gives up on the JSON files: some of their names are Czech,
Chinese and Korean.

## Other settings of 7-Zip

The sizes of 7-Zip were measured along with version 1.1.0, those of Furl are the ones of 1.5.0.
7-Zip can also use PPMd, which is made for text (`-m0=PPMd:o=32:mem=1g`, the best of the three settings tried except for the
programs, where it was `-m0=PPMd -mx9`):

| | 7-Zip -mx9 | 7-Zip PPMd | Furl -2 | Furl -3 |
|---|---:|---:|---:|---:|
| Silesia | 48,689,328 | 47,850,455 | 48,050,559 | 42,358,826 |
| Python source | 20,006,930 | 20,158,009 | 18,114,464 | 17,543,978 |
| Windows programs | 20,496,189 | 21,683,952 | 19,791,207 | 17,486,244 |

On folders with only one kind of file it can be ahead of Furl by more, above all for XML, C headers and HTML.

## Archives of other kinds

The same 212 MB (the twelve files of Silesia) with `bench/formats.py`, best of three runs. The library that Furl uses for them has one thread for most
methods; Furl cuts the data into parts, has them packed side by side and joins the results to ordinary archives.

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

The ZIP files are 4 % larger than those of 7-Zip, which searches harder.

## How to repeat this

```
python tools/benchlock.py --limit 3000 -- python bench/compare.py -n 9 --zstd path\to\zstd.exe --json docs/benchmarks.json silesia.tar folder...
python bench/chart.py
python tools/benchlock.py --limit 3000 -- python bench/formats.py folder
```

Silesia is the usual [corpus](https://sun.aei.polsl.pl/~sdeor/index.php?page=silesia) as one tar file. The Python source is the
source tree of Python 3.12.4 (4,498 files). The packages are what a developer's PC had in its caches, chosen by a hash of their names. The Windows programs are 7 files: `7z.dll`, `KernelBase.dll`,
`Windows.UI.Xaml.dll`, `d3d11.dll`, `mshtml.dll`, `ntoskrnl.exe`, `shell32.dll`. Media are 70 sounds without compression and 36
photographs in JPEG. Other data gives other results; pictures, sound and video that are compressed already hardly shrink with any
of them.
