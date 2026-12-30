# Benchmarks with data that everybody can fetch

14 public collections, 3.7 GB in 17,179 files. Others have chosen what is in them, not we.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/public-dark.svg">
  <img alt="Smaller or larger than 7-Zip Ultra? 9,000 tiny files (JSON): Balanced −39 %, Maximum −40 %, Ultra −53 %; Recorded sounds (WAV): Balanced −35 %, Maximum −35 %, Ultra −36 %; Photographs (PNG): Balanced −11 %, Maximum −20 %, Ultra −22 %; A large table of numbers: Balanced −10 %, Maximum −17 %, Ultra −37 %; A neural network: Balanced −7 %, Maximum −7 %, Ultra −7 %; Log files of servers: Balanced −6 %, Maximum −15 %, Ultra −52 %; PDF and Office files: Balanced −4 %, Maximum −21 %, Ultra −28 %; Photographs (JPEG): Balanced −0.7 %, Maximum −24 %, Ultra −24 %; A system, Ubuntu: Balanced +1 %, Maximum −17 %, Ultra −22 %; A game: Balanced +3 %, Maximum −4 %, Ultra −16 %; A 3D scan: Balanced +4 %, Maximum +2 %, Ultra −27 %; Wikipedia as text: Balanced +5 %, Maximum −7 %, Ultra −1 %; Source code of Linux: Balanced +13 %, Maximum −2 %, Ultra −19 %; A program with its libraries: Balanced +15 %, Maximum −7 %, Ultra −10 %" src="images/public-light.svg">
</picture>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/programs-dark.svg">
  <img alt="All programs. Furl Ultra: size 172 MB, time to pack 14.4 s, time to unpack 10.5 s; Furl Maximum: size 197 MB, time to pack 9.42 s, time to unpack 3.65 s; Furl Balanced: size 220 MB, time to pack 3.37 s, time to unpack 2.61 s; 7-Zip Ultra: size 235 MB, time to pack 145 s, time to unpack 11.6 s; 7-Zip: size 244 MB, time to pack 103 s, time to unpack 10.6 s; Brotli: size 245 MB, time to pack 1,858 s, time to unpack 6.35 s; PPMd: size 253 MB, time to pack 161 s, time to unpack 194 s; xz: size 255 MB, time to pack 75.3 s, time to unpack 5.94 s; Furl Fast: size 257 MB, time to pack 1.55 s, time to unpack 1.52 s; zstd -19: size 262 MB, time to pack 129 s, time to unpack 3.15 s; BZip2: size 278 MB, time to pack 63.6 s, time to unpack 16.9 s; zstd: size 326 MB, time to pack 2.44 s, time to unpack 3.11 s; LZ4: size 464 MB, time to pack 1.97 s, time to unpack 2.57 s" src="images/programs-light.svg">
</picture>

**How they were chosen.** To cover what people keep: text, source code, documents, programs, pictures, sound, tables, logs, models, many small files. The list was written down before anything of it had been measured, three days after the methods of Furl 1.5.6 had been released, and nothing was taken out afterwards.

## Do it yourself

With Python 3.12 or newer, 7-Zip, and Furl:

```
python bench/public.py programs programs
python bench/public.py measure data -- --programs programs --furl furl.exe
```

That fetches 1.2 GB, checks every file, measures, compares everything that was unpacked with the original, and puts your sizes beside these. Sizes are the same on every PC. All of it takes hours, because of the slow programs; `python bench/public.py measure data enwik8 kodak -- ...` only takes two sets.

## All numbers

Furl 1.6.0, 7-Zip 26.06, zstd 1.6.0, LZ4 1.12.0, xz 5.8.5, Brotli 1.2.1, ZPAQ 7.15, on a PC with 12 cores.

What becomes of each collection:

<details open>
<summary><b>Wikipedia as text</b>, 100 MB (enwik8)</summary>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/public/enwik8-dark.svg">
  <img alt="Wikipedia as text. The table below has the numbers." src="images/public/enwik8-light.svg">
</picture>

</details>

<details>
<summary><b>Source code of Linux</b>, 1.5 GB (linux-6.12.tar)</summary>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/public/linux-6-12-tar-dark.svg">
  <img alt="Source code of Linux. The table below has the numbers." src="images/public/linux-6-12-tar-light.svg">
</picture>

</details>

<details>
<summary><b>PDF and Office files</b>, 649 MB (govdocs1-001)</summary>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/public/govdocs1-001-dark.svg">
  <img alt="PDF and Office files. The table below has the numbers." src="images/public/govdocs1-001-light.svg">
</picture>

</details>

<details>
<summary><b>Photographs (PNG)</b>, 15 MB (kodak)</summary>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/public/kodak-dark.svg">
  <img alt="Photographs (PNG). The table below has the numbers." src="images/public/kodak-light.svg">
</picture>

</details>

<details>
<summary><b>Log files of servers</b>, 278 MB (loghub)</summary>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/public/loghub-dark.svg">
  <img alt="Log files of servers. The table below has the numbers." src="images/public/loghub-light.svg">
</picture>

</details>

<details>
<summary><b>A large table of numbers</b>, 75 MB (covertype)</summary>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/public/covertype-dark.svg">
  <img alt="A large table of numbers. The table below has the numbers." src="images/public/covertype-light.svg">
</picture>

</details>

<details>
<summary><b>A neural network</b>, 91 MB (minilm.safetensors)</summary>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/public/minilm-safetensors-dark.svg">
  <img alt="A neural network. The table below has the numbers." src="images/public/minilm-safetensors-light.svg">
</picture>

</details>

<details>
<summary><b>A program with its libraries</b>, 189 MB (vlc-3.0.21)</summary>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/public/vlc-3-0-21-dark.svg">
  <img alt="A program with its libraries. The table below has the numbers." src="images/public/vlc-3-0-21-light.svg">
</picture>

</details>

<details>
<summary><b>A system, Ubuntu</b>, 84 MB (ubuntu-24.04.3.tar)</summary>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/public/ubuntu-24-04-3-tar-dark.svg">
  <img alt="A system, Ubuntu. The table below has the numbers." src="images/public/ubuntu-24-04-3-tar-light.svg">
</picture>

</details>

<details>
<summary><b>A game</b>, 62 MB (freedoom-0.13.0)</summary>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/public/freedoom-0-13-0-dark.svg">
  <img alt="A game. The table below has the numbers." src="images/public/freedoom-0-13-0-light.svg">
</picture>

</details>

<details>
<summary><b>Recorded sounds (WAV)</b>, 527 MB (nsynth-test)</summary>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/public/nsynth-test-dark.svg">
  <img alt="Recorded sounds (WAV). The table below has the numbers." src="images/public/nsynth-test-light.svg">
</picture>

</details>

<details>
<summary><b>A 3D scan</b>, 43 MB (stanford-dragon)</summary>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/public/stanford-dragon-dark.svg">
  <img alt="A 3D scan. The table below has the numbers." src="images/public/stanford-dragon-light.svg">
</picture>

</details>

<details>
<summary><b>9,000 tiny files (JSON)</b>, 7 MB (github-users)</summary>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/public/github-users-dark.svg">
  <img alt="9,000 tiny files (JSON). The table below has the numbers." src="images/public/github-users-light.svg">
</picture>

</details>

<details>
<summary><b>Photographs (JPEG)</b>, 61 MB (flowers17)</summary>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/public/flowers17-dark.svg">
  <img alt="Photographs (JPEG). The table below has the numbers." src="images/public/flowers17-light.svg">
</picture>

</details>

What else it takes:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/programs-more-dark.svg">
  <img alt="Processor time and memory. Furl Fast: processor time to pack 21.9 s, memory to pack 241 MB, memory to unpack 179 MB; Furl Balanced: processor time to pack 58.8 s, memory to pack 388 MB, memory to unpack 237 MB; Furl Maximum: processor time to pack 151 s, memory to pack 602 MB, memory to unpack 320 MB; Furl Ultra: processor time to pack 229 s, memory to pack 480 MB, memory to unpack 248 MB; zstd: processor time to pack 5.71 s, memory to pack 75.8 MB, memory to unpack 13.5 MB; zstd -19: processor time to pack 382 s, memory to pack 467 MB, memory to unpack 19.8 MB; LZ4: processor time to pack 3.53 s, memory to pack 23.7 MB, memory to unpack 36.0 MB; 7-Zip: processor time to pack 223 s, memory to pack 599 MB, memory to unpack 159 MB; 7-Zip Ultra: processor time to pack 269 s, memory to pack 1,151 MB, memory to unpack 158 MB; xz: processor time to pack 296 s, memory to pack 622 MB, memory to unpack 197 MB; Brotli: processor time to pack 1,856 s, memory to pack 214 MB, memory to unpack 26.6 MB; BZip2: processor time to pack 1,129 s, memory to pack 230 MB, memory to unpack 13.9 MB; PPMd: processor time to pack 161 s, memory to pack 267 MB, memory to unpack 264 MB" src="images/programs-more-light.svg">
</picture>

All cores together: four cores for a second count as four. That is closer to what it costs in energy than the time on the clock.

<details>
<summary><b>Tables</b> of size, time, processor time and memory</summary>

**Size against 7-Zip Ultra, below zero is smaller**

| | Furl Fast | Furl Balanced | Furl Maximum | Furl Ultra | zstd | zstd -19 | LZ4 | 7-Zip | 7-Zip Ultra | xz | Brotli | BZip2 | PPMd | ZPAQ |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| enwik8 | +27.6 % | +5.1 % | −6.5 % | −1.4 % | +42.9 % | +8.6 % | +129.8 % | +2.4 % | same | +7.5 % | +3.8 % | +17.0 % | −6.6 % | −20.9 % |
| linux-6.12.tar | +38.1 % | +13.1 % | −2.0 % | −19.2 % | +56.3 % | +8.2 % | +184.3 % | +6.4 % | same | +7.1 % | +2.2 % | +27.7 % | +1.7 % |  |
| govdocs1-001 | +7.2 % | −3.7 % | −21.5 % | −27.6 % | +13.9 % | +1.6 % | +41.0 % | +1.0 % | same | +0.4 % | −0.2 % | +7.9 % | +6.3 % |  |
| kodak | −0.2 % | −11.5 % | −20.5 % | −21.9 % | +0.4 % | +0.2 % | +0.4 % | same | same | +0.1 % | +0.4 % | +0.3 % | +0.8 % | −1.3 % |
| loghub | +14.2 % | −5.8 % | −14.7 % | −52.2 % | +47.2 % | −6.1 % | +159.2 % | +12.5 % | same | −0.9 % | −12.4 % | +8.1 % | −8.7 % |  |
| covertype | +20.2 % | −10.3 % | −17.0 % | −37.2 % | +44.5 % | −0.4 % | +128.4 % | +3.4 % | same | −0.6 % | −11.9 % | −7.8 % | −12.3 % | −24.8 % |
| minilm.safetensors | +0.4 % | −6.7 % | −6.9 % | −7.0 % | +2.2 % | +2.0 % | +11.5 % | +0.4 % | same | +1.1 % | +0.7 % | +4.2 % | +0.7 % | −8.8 % |
| vlc-3.0.21 | +30.4 % | +14.7 % | −6.8 % | −9.6 % | +85.1 % | +35.1 % | +194.7 % | +14.5 % | same | +28.4 % | +22.2 % | +81.4 % | +43.1 % |  |
| ubuntu-24.04.3.tar | +17.6 % | +1.0 % | −16.5 % | −22.3 % | +39.4 % | +12.3 % | +112.8 % | +2.5 % | same | +5.6 % | +4.3 % | +34.3 % | +17.3 % | −13.4 % |
| freedoom-0.13.0 | +27.4 % | +3.1 % | −3.9 % | −16.3 % | +83.0 % | +54.7 % | +192.5 % | +1.0 % | same | +36.2 % | +42.6 % | +88.8 % | +65.2 % | −10.6 % |
| nsynth-test | −36.3 % | −35.3 % | −35.5 % | −35.7 % | +48.9 % | +40.0 % | +78.3 % | +0.7 % | same | +24.8 % | +24.6 % | +8.4 % | +4.5 % |  |
| stanford-dragon | +30.9 % | +3.8 % | +2.5 % | −26.9 % | +68.9 % | +14.4 % | +169.2 % | +0.3 % | same | same | +8.5 % | +28.8 % | +48.0 % | −29.2 % |
| github-users | −19.9 % | −39.4 % | −40.1 % | −52.8 % | +47.9 % | +3.8 % | +146.4 % | +9.2 % | same | +18.1 % | −14.4 % | −3.4 % | −21.5 % | −10.1 % |
| flowers17 | −1.2 % | −0.7 % | −24.2 % | −24.2 % | +0.1 % | −0.3 % | +1.7 % | same | same | +0.3 % | −0.7 % | +0.6 % | −1.1 % | −3.4 % |
| **Mean** | **+9.0 %** | **−6.6 %** | **−16.2 %** | **−26.9 %** | **+38.7 %** | **+11.2 %** | **+97.2 %** | **+3.8 %** | **same** | **+8.5 %** | **+4.0 %** | **+18.3 %** | **+7.4 %** |  |

**Time to pack in seconds, the best run**

| | Furl Fast | Furl Balanced | Furl Maximum | Furl Ultra | zstd | zstd -19 | LZ4 | 7-Zip | 7-Zip Ultra | xz | Brotli | BZip2 | PPMd | ZPAQ |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| enwik8 | 0.08 | 0.18 | 0.45 | 1.23 | 0.16 | 22.5 | 0.08 | 46.0 | 52.2 | 13.5 | 180 | 5.78 | 19.0 | 163 |
| linux-6.12.tar | 0.94 | 1.88 | 5.67 | 8.80 | 1.09 | 63.5 | 0.80 | 43.4 | 104 | 26.1 | 2,089 | 57.5 | 112 |  |
| govdocs1-001 | 0.44 | 2.58 | 11.0 | 15.1 | 1.16 | 38.0 | 1.06 | 45.8 | 71.7 | 20.8 | 1,273 | 38.3 | 119 |  |
| kodak | 0.03 | 0.28 | 0.50 | 1.00 | 0.04 | 2.94 | 0.04 | 0.85 | 0.86 | 3.55 | 14.6 | 1.50 | 6.08 | 50.6 |
| loghub | 0.20 | 0.33 | 1.07 | 1.26 | 0.45 | 25.1 | 0.46 | 10.2 | 36.2 | 7.62 | 441 | 10.6 | 11.2 |  |
| covertype | 0.34 | 0.41 | 4.13 | 0.85 | 0.14 | 19.0 | 0.10 | 14.5 | 19.5 | 7.10 | 143 | 3.61 | 6.78 | 102 |
| minilm.safetensors | 0.10 | 0.24 | 0.86 | 2.62 | 0.09 | 10.1 | 0.09 | 8.61 | 8.03 | 7.31 | 202 | 7.72 | 42.7 | 219 |
| vlc-3.0.21 | 0.24 | 0.42 | 1.19 | 2.53 | 0.41 | 12.9 | 0.39 | 27.3 | 30.1 | 8.37 | 398 | 11.8 | 23.9 |  |
| ubuntu-24.04.3.tar | 0.10 | 0.15 | 0.59 | 1.25 | 0.11 | 10.8 | 0.06 | 12.5 | 14.5 | 6.94 | 178 | 4.33 | 11.3 | 145 |
| freedoom-0.13.0 | 0.09 | 0.19 | 0.59 | 1.20 | 0.13 | 8.68 | 0.10 | 8.40 | 9.37 | 6.31 | 143 | 3.83 | 8.17 | 97.2 |
| nsynth-test | 0.72 | 1.67 | 2.01 | 2.77 | 1.29 | 20.2 | 1.14 | 27.7 | 74.9 | 10.7 | 1,180 | 31.8 | 115 |  |
| stanford-dragon | 0.06 | 0.25 | 0.40 | 0.52 | 0.11 | 17.7 | 0.08 | 12.3 | 14.8 | 11.7 | 70.8 | 2.26 | 5.97 | 99.3 |
| github-users | 0.13 | 0.14 | 0.15 | 0.29 | 0.76 | 3.89 | 0.76 | 0.99 | 1.23 | 1.86 | 14.6 | 1.32 | 1.23 | 9.70 |
| flowers17 | 0.17 | 0.12 | 0.49 | 0.65 | 0.25 | 7.91 | 0.23 | 4.96 | 5.18 | 6.47 | 159 | 5.00 | 24.3 | 204 |

**Time to unpack in seconds, the best run**

| | Furl Fast | Furl Balanced | Furl Maximum | Furl Ultra | zstd | zstd -19 | LZ4 | 7-Zip | 7-Zip Ultra | xz | Brotli | BZip2 | PPMd | ZPAQ |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| enwik8 | 0.05 | 0.11 | 0.17 | 0.80 | 0.12 | 0.14 | 0.06 | 0.80 | 0.80 | 0.27 | 0.31 | 1.05 | 20.1 | 165 |
| linux-6.12.tar | 0.52 | 1.12 | 1.43 | 6.91 | 1.20 | 1.22 | 0.72 | 1.78 | 2.27 | 2.09 | 2.26 | 11.2 | 118 |  |
| govdocs1-001 | 0.47 | 0.95 | 2.06 | 6.83 | 1.34 | 1.36 | 1.33 | 2.25 | 3.60 | 1.79 | 3.33 | 8.61 | 132 |  |
| kodak | 0.03 | 0.11 | 0.21 | 0.79 | 0.05 | 0.04 | 0.04 | 0.15 | 0.15 | 0.14 | 0.04 | 0.35 | 6.71 | 51.5 |
| loghub | 0.27 | 0.33 | 0.44 | 0.98 | 0.80 | 0.74 | 0.77 | 1.20 | 1.49 | 0.85 | 0.95 | 2.92 | 12.8 |  |
| covertype | 0.04 | 0.07 | 0.21 | 0.46 | 0.11 | 0.11 | 0.10 | 0.40 | 0.39 | 0.19 | 0.21 | 0.80 | 7.23 | 103 |
| minilm.safetensors | 0.05 | 0.18 | 0.23 | 0.82 | 0.10 | 0.10 | 0.06 | 2.27 | 2.42 | 0.67 | 0.80 | 1.65 | 46.8 | 222 |
| vlc-3.0.21 | 0.27 | 0.36 | 0.34 | 1.04 | 0.69 | 0.61 | 0.64 | 2.01 | 1.92 | 0.72 | 1.09 | 2.62 | 26.2 |  |
| ubuntu-24.04.3.tar | 0.06 | 0.09 | 0.15 | 0.67 | 0.09 | 0.11 | 0.05 | 0.64 | 0.64 | 0.28 | 0.28 | 0.84 | 12.3 | 147 |
| freedoom-0.13.0 | 0.06 | 0.10 | 0.15 | 0.63 | 0.09 | 0.11 | 0.09 | 0.45 | 0.45 | 0.28 | 0.30 | 0.65 | 8.95 | 98.7 |
| nsynth-test | 1.91 | 1.40 | 1.45 | 2.42 | 2.79 | 2.76 | 2.68 | 5.50 | 7.18 | 3.15 | 5.31 | 6.97 | 126 |  |
| stanford-dragon | 0.03 | 0.07 | 0.07 | 0.41 | 0.07 | 0.08 | 0.07 | 0.40 | 0.39 | 0.24 | 0.18 | 0.35 | 6.34 | 100 |
| github-users | 2.75 | 2.72 | 2.76 | 2.72 | 3.64 | 3.49 | 3.49 | 5.20 | 5.29 | 3.48 | 3.44 | 5.21 | 5.57 | 19.4 |
| flowers17 | 0.46 | 0.42 | 0.45 | 0.45 | 0.71 | 0.69 | 0.66 | 2.01 | 2.02 | 0.92 | 1.00 | 1.79 | 27.5 | 209 |

**Processor time to pack in seconds, all cores together**

| | Furl Fast | Furl Balanced | Furl Maximum | Furl Ultra | zstd | zstd -19 | LZ4 | 7-Zip | 7-Zip Ultra | xz | Brotli | BZip2 | PPMd | ZPAQ |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| enwik8 | 1.08 | 3.72 | 8.05 | 22.3 | 0.56 | 63.6 | 0.30 | 58.3 | 65.4 | 51.6 | 179 | 125 | 19.0 | 244 |
| linux-6.12.tar | 18.6 | 39.3 | 124 | 195 | 4.39 | 645 | 3.08 | 427 | 562 | 520 | 2,086 | 1,332 | 111 |  |
| govdocs1-001 | 8.86 | 52.0 | 225 | 314 | 3.33 | 304 | 2.02 | 175 | 210 | 266 | 1,271 | 766 | 119 |  |
| kodak | 0.17 | 3.62 | 7.08 | 8.08 | 0.03 | 2.91 | 0.06 | 1.83 | 1.67 | 3.58 | 14.6 | 22.6 | 6.05 | 50.5 |
| loghub | 3.56 | 6.66 | 20.9 | 23.6 | 0.88 | 171 | 0.62 | 27.7 | 53.5 | 48.8 | 440 | 217 | 11.2 |  |
| covertype | 5.23 | 6.34 | 27.6 | 13.9 | 0.36 | 41.3 | 0.25 | 18.1 | 24.3 | 21.0 | 143 | 74.0 | 6.75 | 114 |
| minilm.safetensors | 1.34 | 5.03 | 15.1 | 44.5 | 0.28 | 26.6 | 0.09 | 15.9 | 15.5 | 25.0 | 202 | 165 | 42.5 | 298 |
| vlc-3.0.21 | 4.36 | 7.36 | 22.1 | 48.8 | 1.19 | 59.8 | 0.66 | 41.6 | 46.0 | 47.4 | 398 | 219 | 26.2 |  |
| ubuntu-24.04.3.tar | 1.42 | 2.91 | 9.88 | 23.3 | 0.33 | 24.0 | 0.16 | 19.3 | 22.5 | 20.5 | 177 | 86.8 | 11.3 | 178 |
| freedoom-0.13.0 | 0.91 | 2.94 | 9.77 | 22.4 | 0.38 | 17.2 | 0.17 | 12.9 | 14.3 | 15.0 | 143 | 74.5 | 8.16 | 96.8 |
| nsynth-test | 15.1 | 36.4 | 39.1 | 47.4 | 2.89 | 156 | 1.52 | 143 | 193 | 153 | 1,178 | 614 | 116 |  |
| stanford-dragon | 0.89 | 4.88 | 5.31 | 8.58 | 0.31 | 26.4 | 0.14 | 18.8 | 21.2 | 20.5 | 70.7 | 49.0 | 5.95 | 99.2 |
| github-users | 1.00 | 1.27 | 1.80 | 2.09 | 0.86 | 3.89 | 0.77 | 1.44 | 2.06 | 2.61 | 14.6 | 4.67 | 1.23 | 9.67 |
| flowers17 | 3.03 | 2.14 | 9.06 | 9.48 | 0.45 | 15.3 | 0.28 | 8.91 | 9.34 | 15.4 | 158 | 107 | 24.2 | 203 |

**Memory to pack in megabytes, at most**

| | Furl Fast | Furl Balanced | Furl Maximum | Furl Ultra | zstd | zstd -19 | LZ4 | 7-Zip | 7-Zip Ultra | xz | Brotli | BZip2 | PPMd | ZPAQ |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| enwik8 | 111 | 311 | 470 | 313 | 81 | 387 | 20 | 402 | 1,049 | 522 | 215 | 238 | 278 | 1,508 |
| linux-6.12.tar | 451 | 815 | 1,605 | 1,102 | 79 | 1,601 | 19 | 5,801 | 15,710 | 3,084 | 218 | 235 | 278 |  |
| govdocs1-001 | 828 | 1,452 | 1,866 | 1,287 | 100 | 1,745 | 32 | 2,622 | 6,794 | 3,141 | 238 | 277 | 279 |  |
| kodak | 64 | 283 | 405 | 407 | 44 | 128 | 28 | 187 | 187 | 139 | 159 | 200 | 260 | 322 |
| loghub | 482 | 708 | 821 | 528 | 76 | 1,066 | 18 | 1,101 | 2,838 | 1,370 | 207 | 222 | 279 |  |
| covertype | 1,030 | 1,024 | 2,003 | 1,019 | 75 | 350 | 20 | 402 | 826 | 352 | 218 | 223 | 278 | 688 |
| minilm.safetensors | 170 | 197 | 552 | 526 | 123 | 435 | 26 | 402 | 967 | 568 | 216 | 275 | 278 | 1,263 |
| vlc-3.0.21 | 486 | 725 | 955 | 1,002 | 85 | 760 | 28 | 653 | 1,521 | 1,028 | 247 | 280 | 308 |  |
| ubuntu-24.04.3.tar | 164 | 207 | 616 | 577 | 87 | 367 | 22 | 402 | 906 | 495 | 237 | 247 | 278 | 1,335 |
| freedoom-0.13.0 | 165 | 313 | 484 | 475 | 88 | 262 | 28 | 402 | 637 | 380 | 239 | 248 | 278 | 866 |
| nsynth-test | 653 | 453 | 690 | 677 | 96 | 1,828 | 31 | 2,127 | 5,505 | 2,914 | 232 | 280 | 284 |  |
| stanford-dragon | 119 | 372 | 416 | 171 | 70 | 234 | 24 | 393 | 471 | 232 | 237 | 237 | 278 | 624 |
| github-users | 42 | 62 | 91 | 93 | 27 | 110 | 14 | 105 | 105 | 123 | 147 | 87 | 150 | 197 |
| flowers17 | 232 | 238 | 215 | 226 | 89 | 302 | 31 | 403 | 628 | 423 | 217 | 277 | 279 | 939 |

</details>

<details>
<summary><b>The data:</b> what it is, where it comes from, on what terms</summary>

Nothing of it comes with Furl. Six small files of VLC also lie in the folders with [single kinds of files](BENCHMARKS-KINDS.md).

| | What | Files | Bytes | From | Terms |
|---|---|---:|---:|---|---|
| enwik8 | the first 100 million bytes of the English Wikipedia of 2006, one file of text | 1 | 100,000,000 | [Matt Mahoney, Large Text Compression Benchmark](https://mattmahoney.net/dc/textdata.html) | text of Wikipedia: CC BY-SA and GFDL |
| linux-6.12.tar | source code of the Linux kernel 6.12, one TAR file | 1 | 1,546,106,880 | [kernel.org](https://www.kernel.org/) | GPL-2.0 with the exception for system calls |
| govdocs1-001 | documents from web sites of the US government: PDF, Word, Excel, PowerPoint, HTML, text, pictures; 976 files, one of a thousand parts of that collection | 976 | 649,071,391 | [Digital Corpora, GovDocs1](https://digitalcorpora.org/corpora/file-corpora/files/) | may be used and passed on freely, says the page |
| kodak | 24 photographs without losses, PNG | 24 | 15,394,305 | [Eastman Kodak, by way of Rich Franzen](https://r0k.us/graphics/kodak/) | released by Kodak for unrestricted use, says the page |
| loghub | logs of servers, phones and programs: all sets of Loghub whose download is below 10 MB | 993 | 277,877,992 | [Loghub (Zhu, He, He, Liu, Lyu: a large collection of system log datasets, ISSRE 2023)](https://zenodo.org/records/8196385) | CC BY 4.0 |
| covertype | a table of 581,012 pieces of forest with 55 numbers each, as text | 3 | 75,188,774 | [Jock Blackard, UCI Machine Learning Repository](https://archive.ics.uci.edu/dataset/31/covertype) | CC BY 4.0 |
| minilm.safetensors | a small neural network for language, 32-bit floating point numbers | 1 | 90,868,376 | [Sentence Transformers, all-MiniLM-L6-v2](https://huggingface.co/sentence-transformers/all-MiniLM-L6-v2) | Apache-2.0 |
| vlc-3.0.21 | a program for Windows, 64 bits, with its libraries, skins and translations | 591 | 189,355,723 | [VideoLAN](https://www.videolan.org/vlc/) | GPL-2.0 or later |
| ubuntu-24.04.3.tar | the base system of Ubuntu 24.04.3 for Intel and AMD processors, one TAR file | 1 | 84,101,120 | [Canonical](https://cdimage.ubuntu.com/ubuntu-base/releases/24.04/release/) | free software under many licences, each in the package |
| freedoom-0.13.0 | a game: levels, pictures, sounds and music in two WAD files | 10 | 61,716,528 | [the Freedoom project](https://freedoom.github.io/) | BSD, 3 clauses |
| nsynth-test | 4,096 notes of instruments, 16-bit WAV, and a JSON file about them | 4,097 | 527,324,203 | [Magenta, Google: NSynth, the part for tests](https://magenta.tensorflow.org/datasets/nsynth) | CC BY 4.0 |
| stanford-dragon | a scanned figure as a mesh of points and triangles, in four resolutions, PLY as text | 5 | 43,189,125 | [Stanford 3D Scanning Repository](https://graphics.stanford.edu/data/3Dscanrep/) | free for research, not for commercial use without asking |
| github-users | records about users of GitHub, a small JSON file each | 9,114 | 7,484,607 | [the zstd project, as a sample for its dictionaries](https://github.com/facebook/zstd/releases/tag/v1.1.3) | published with zstd 1.1.3, without terms of its own |
| flowers17 | 1,360 photographs of flowers, JPEG | 1,362 | 60,640,185 | [Visual Geometry Group, University of Oxford](https://www.robots.ox.ac.uk/~vgg/data/flowers/17/) | for research; the photographs belong to those who took them |

</details>

ZPAQ, by far the slowest, was only measured with the sets below 110 MB. zstd, LZ4, xz and Brotli only know single files and got folders by way of the `tar.exe` of Windows. BZip2 and PPMd are the methods of 7-Zip. Programs without another word ran with their default settings.
