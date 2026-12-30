# Benchmarks with single kinds of files

339 folders, each with one kind of files and nothing else.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/kinds-levels-dark.svg">
  <img alt="Smaller or larger than 7-Zip Ultra? Packages, packed files: Balanced −18 %, Maximum −23 %, Ultra −30 %; Office files, PDF, mail: Balanced −11 %, Maximum −21 %, Ultra −31 %; Sound: Balanced −10 %, Maximum −10 %, Ultra −13 %; Photographs and pictures: Balanced −7 %, Maximum −10 %, Ultra −17 %; Other text (JSON, XML, logs): Balanced −6 %, Maximum −7 %, Ultra −24 %; Databases, science, maps: Balanced −6 %, Maximum −10 %, Ultra −18 %; Games and 3D: Balanced −6 %, Maximum −9 %, Ultra −19 %; Source code: Balanced −4 %, Maximum −4 %, Ultra −21 %; Windows and Linux programs: Balanced +1 %, Maximum −8 %, Ultra −20 %; Fonts and translations: Balanced +4 %, Maximum −2 %, Ultra −13 %; Video: Balanced +6 %, Maximum −3 %, Ultra −3 %; Programs for ARM, Java, web: Balanced +7 %, Maximum −3 %, Ultra −15 %" src="images/kinds-levels-light.svg">
</picture>

Balanced makes 216 of them smaller than 7-Zip Ultra, Maximum 269. What we do about the others stands on the [dream sheet](DREAM-SHEET.md).

**Nobody could have made Furl for these files.** They were collected on 27 and 28 December 2026, from installed programs, development kits and public files, after the methods of Furl 1.5 had been released. Most folders have a megabyte or two; in a large folder more repeats, and that is where Furl gains most.
The files belong to others, so they cannot be published. For numbers that you can check there are the [public collections](BENCHMARKS-PUBLIC.md).

## Every kind

525 MB in 6,303 files. Sizes against 7-Zip Ultra, below zero is smaller. There are two folders of most kinds, collected on different days; a graph shows their mean, and the table below it each of them.

<details open>
<summary><b>Packages, packed files</b>, 10 kinds: 18 % smaller than 7-Zip Ultra at Balanced</summary>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/kinds/packages-packed-files-dark.svg">
  <img alt="Packages, packed files. The table below has the numbers." src="images/kinds/packages-packed-files-light.svg">
</picture>

| Kind | Folder | Files | Bytes | 7-Zip Ultra | zstd | Fast | Balanced | Maximum | Ultra |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| NuGet packages, wheels | nupkg-whl | 6 | 1,284,086 | 1,123,748 | +0.5 % | +0.6 % | −43.8 % | −49.5 % | −52.3 % |
| NuGet packages, wheels | nupkg-whl (2) | 7 | 1,354,870 | 1,186,599 | +2.3 % | +1.9 % | −31.7 % | −38.5 % | −46.0 % |
| Java packages (.jar) | jar | 17 | 1,256,519 | 1,047,783 | +0.5 % | +2.7 % | −38.0 % | −51.9 % | −59.3 % |
| Java packages (.jar) | jar (2) | 10 | 1,247,803 | 727,870 | +6.4 % | +7.1 % | −26.1 % | −36.7 % | −51.2 % |
| GZIP | gzip | 16 | 1,327,747 | 1,327,998 | +0.2 % | −0.1 % | −26.1 % | −27.2 % | −35.7 % |
| GZIP | gzip (2) | 13 | 1,270,679 | 1,261,717 | +0.6 % | +0.2 % | −37.0 % | −39.9 % | −49.0 % |
| ZIP | zip | 12 | 1,326,887 | 1,143,796 | +0.8 % | +0.5 % | −28.6 % | −32.2 % | −39.6 % |
| ZIP | zip (2) | 14 | 1,624,634 | 1,498,465 | +0.5 % | +0.4 % | −32.2 % | −37.8 % | −49.5 % |
| MSIX, APPX, APK | msix | 8 | 2,447,854 | 1,509,248 | +9.3 % | +2.8 % | −27.9 % | −32.2 % | −45.5 % |
| MSIX, APPX, APK | msix (2) | 14 | 1,305,025 | 886,705 | +0.4 % | +0.7 % | −14.0 % | −31.5 % | −38.8 % |
| TAR | tar | 1 | 6,195,200 | 2,344,465 | +12.2 % | +4.9 % | −7.9 % | −14.4 % | −24.0 % |
| TAR | tar (2) | 1 | 6,072,320 | 2,744,208 | +8.7 % | +1.9 % | −13.6 % | −17.6 % | −25.6 % |
| Images of disks | disk-images | 6 | 5,129,079 | 3,859,093 | +3.3 % | +3.2 % | +0.5 % | −0.4 % | −1.0 % |
| Images of disks | disk-images (2) | 2 | 4,194,304 | 1,136,292 | +25.7 % | +7.9 % | −5.2 % | −15.7 % | −24.0 % |
| 7z, XZ, Zstandard, BZip2 | zstd-7z-bz2 | 11 | 1,439,232 | 1,218,415 | +0.3 % | same | same | −0.2 % | −0.4 % |
| 7z, XZ, Zstandard, BZip2 | zstd-7z-bz2 (2) | 15 | 1,293,103 | 1,293,743 | +0.2 % | same | same | same | same |
| CAB | cab | 17 | 1,473,503 | 1,338,770 | +0.3 % | +1.5 % | +1.2 % | same | same |
| CAB | cab (2) | 4 | 1,768,323 | 1,766,915 | +0.3 % | same | same | +0.1 % | +0.1 % |
| Windows Installer (.msi) | msi | 3 | 1,683,456 | 1,159,953 | +6.8 % | +1.9 % | −1.0 % | −0.1 % | −1.4 % |
| Windows Installer (.msi) | msi (2) | 9 | 1,409,536 | 820,672 | +0.3 % | +7.8 % | +7.3 % | same | same |

</details>

<details>
<summary><b>Office files, PDF, mail</b>, 10 kinds: 11 % smaller than 7-Zip Ultra at Balanced</summary>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/kinds/office-files-pdf-mail-dark.svg">
  <img alt="Office files, PDF, mail. The table below has the numbers." src="images/kinds/office-files-pdf-mail-light.svg">
</picture>

| Kind | Folder | Files | Bytes | 7-Zip Ultra | zstd | Fast | Balanced | Maximum | Ultra |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Word, Excel, PowerPoint | office-xml | 7 | 2,222,543 | 1,952,969 | +2.3 % | +2.1 % | −30.1 % | −39.9 % | −45.1 % |
| Word, Excel, PowerPoint | office-xml (2) | 14 | 2,123,340 | 1,770,157 | +3.2 % | +3.5 % | −35.6 % | −44.8 % | −50.7 % |
| PDF | pdf | 4 | 2,416,992 | 1,644,216 | +3.7 % | +2.0 % | −26.8 % | −33.3 % | −40.5 % |
| PDF | pdf (2) | 11 | 2,227,448 | 1,944,179 | +0.9 % | +0.4 % | −34.7 % | −44.8 % | −47.6 % |
| Spreadsheets | spreadsheets | 5 | 741,835 | 328,899 | +11.3 % | +5.9 % | −34.6 % | −42.2 % | −61.6 % |
| Spreadsheets | spreadsheets (2) | 3 | 1,531,394 | 1,316,971 | +4.0 % | +2.5 % | +1.1 % | −82.0 % | −83.5 % |
| RTF | rtf | 13 | 1,251,155 | 93,916 | +42.7 % | +49.4 % | −13.4 % | −14.4 % | −29.4 % |
| RTF | rtf (2) | 5 | 2,058,660 | 261,547 | +25.1 % | +22.4 % | −13.7 % | −7.6 % | −16.3 % |
| Manuals of Unix | manuals | 38 | 1,288,644 | 175,529 | +23.9 % | −3.4 % | −8.3 % | −8.5 % | −25.6 % |
| Manuals of Unix | manuals (2) | 40 | 954,649 | 87,110 | +30.6 % | +3.9 % | −4.1 % | −4.6 % | −30.2 % |
| Mail | mail | 40 | 899,033 | 147,810 | +22.6 % | +2.4 % | −2.3 % | −2.7 % | −10.6 % |
| Mail | mail (2) | 2 | 1,132,978 | 170,736 | +19.8 % | +13.2 % | −5.1 % | −5.2 % | −17.3 % |
| OneNote | onenote | 4 | 3,737,344 | 2,587,428 | +8.9 % | +1.5 % | −1.0 % | −20.8 % | −21.9 % |
| OneNote | onenote (2) | 1 | 292,674 | 289,931 | +1.3 % | −0.1 % | same | same | −0.2 % |
| Windows help (.chm) | help-files | 11 | 1,230,713 | 1,088,328 | +0.2 % | +0.5 % | +0.1 % | same | same |
| Windows help (.chm) | help-files (2) | 10 | 1,243,358 | 1,151,929 | −0.2 % | +0.2 % | −0.1 % | −0.1 % | −0.1 % |
| PostScript, EPS | postscript | 11 | 92,430 | 16,138 | +27.8 % | +6.7 % | +0.5 % | same | −25.4 % |
| PostScript, EPS | postscript (2) | 5 | 11,535 | 2,670 | +7.3 % | +2.0 % | −0.3 % | −0.8 % | −16.7 % |
| Office up to 2003 (.doc, .xls) | word-old | 7 | 1,367,040 | 463,341 | +7.7 % | +18.3 % | +9.8 % | +23.4 % | +21.8 % |
| Office up to 2003 (.doc, .xls) | word-old (2) | 2 | 122,668 | 26,845 | +30.2 % | +20.0 % | +6.6 % | +2.8 % | −15.1 % |

</details>

<details>
<summary><b>Sound</b>, 8 kinds: 10 % smaller than 7-Zip Ultra at Balanced</summary>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/kinds/sound-dark.svg">
  <img alt="Sound. The table below has the numbers." src="images/kinds/sound-light.svg">
</picture>

| Kind | Folder | Files | Bytes | 7-Zip Ultra | zstd | Fast | Balanced | Maximum | Ultra |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| WAV and AIFF, other numbers | sound-other-numbers | 7 | 7,845,748 | 2,477,233 | +44.6 % | −41.1 % | −41.1 % | −41.2 % | −41.2 % |
| WAV and AIFF, other numbers | sound-other-numbers (2) | 11 | 3,218,562 | 1,820,367 | +24.5 % | −17.2 % | −22.6 % | −22.9 % | −23.5 % |
| WAV | wav | 23 | 3,284,450 | 2,127,019 | +21.8 % | −26.4 % | −26.9 % | −25.2 % | −25.6 % |
| WAV | wav (2) | 14 | 4,495,408 | 2,210,846 | +23.7 % | −27.1 % | −27.4 % | −17.4 % | −17.6 % |
| Sound banks | sound-banks | 1 | 1,048,576 | 846,073 | +9.7 % | −5.8 % | −14.8 % | −8.8 % | −14.0 % |
| MIDI, tracker music | midi-tracker | 17 | 1,593,850 | 349,764 | +19.8 % | +16.8 % | −4.5 % | −21.4 % | −35.2 % |
| MIDI, tracker music | midi-tracker (2) | 19 | 207,937 | 55,978 | +28.0 % | +7.0 % | +0.4 % | +0.3 % | −18.4 % |
| MP3, M4A | mp3-m4a | 17 | 1,288,593 | 1,105,096 | +0.8 % | −0.2 % | −0.5 % | −0.5 % | −0.6 % |
| MP3, M4A | mp3-m4a (2) | 15 | 1,346,554 | 1,152,123 | +0.7 % | −0.4 % | −0.5 % | −0.4 % | −0.4 % |
| Opus, AAC | opus-aac | 23 | 570,612 | 561,749 | +0.1 % | −0.2 % | −0.3 % | −0.3 % | −0.3 % |
| Opus, AAC | opus-aac (2) | 14 | 420,605 | 409,684 | −0.1 % | −0.1 % | −0.3 % | −0.3 % | −0.3 % |
| Ogg Vorbis | ogg | 6 | 1,272,937 | 1,246,910 | +0.7 % | −0.1 % | −0.1 % | −0.5 % | −0.4 % |
| Ogg Vorbis | ogg (2) | 7 | 1,532,117 | 1,501,914 | +0.9 % | −0.1 % | +0.1 % | −0.3 % | −0.3 % |
| FLAC | flac | 7 | 1,366,259 | 1,347,972 | +0.1 % | −0.1 % | −0.3 % | −0.5 % | −0.5 % |
| FLAC | flac (2) | 13 | 1,017,006 | 963,642 | +1.4 % | +1.0 % | +1.0 % | +1.0 % | +1.0 % |

</details>

<details>
<summary><b>Photographs and pictures</b>, 15 kinds: 7 % smaller than 7-Zip Ultra at Balanced</summary>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/kinds/photographs-and-pictures-dark.svg">
  <img alt="Photographs and pictures. The table below has the numbers." src="images/kinds/photographs-and-pictures-light.svg">
</picture>

| Kind | Folder | Files | Bytes | 7-Zip Ultra | zstd | Fast | Balanced | Maximum | Ultra |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| GIF | gif | 40 | 1,098,916 | 982,210 | +2.8 % | +2.5 % | −20.7 % | −28.8 % | −36.0 % |
| GIF | gif (2) | 11 | 1,263,708 | 1,109,398 | +2.4 % | +1.7 % | −27.0 % | −32.0 % | −41.0 % |
| Drawings (EMF, WMF) | metafiles | 33 | 344,870 | 122,200 | +49.1 % | −15.1 % | −14.4 % | −14.4 % | −24.9 % |
| Drawings (EMF, WMF) | metafiles (2) | 24 | 237,946 | 92,425 | +54.3 % | −15.3 % | −15.4 % | −15.5 % | −24.6 % |
| PNG | png | 40 | 1,716,128 | 1,575,226 | +3.3 % | +0.5 % | −10.3 % | −22.9 % | −33.3 % |
| PNG | png (2) | 24 | 2,402,548 | 2,367,270 | +0.6 % | +0.2 % | −15.3 % | −23.9 % | −28.8 % |
| Icons | icons | 20 | 1,242,543 | 315,525 | +15.6 % | +14.7 % | −11.7 % | −18.4 % | −30.6 % |
| Icons | icons (2) | 18 | 1,265,475 | 286,786 | +17.6 % | +15.4 % | −11.7 % | −10.9 % | −28.6 % |
| BMP | bmp | 40 | 1,660,158 | 140,837 | +41.5 % | +7.7 % | +0.8 % | +0.8 % | −11.2 % |
| BMP | bmp (2) | 19 | 2,195,382 | 711,983 | +42.5 % | +4.4 % | −13.8 % | −14.5 % | −21.6 % |
| Colour tables | colour-tables | 8 | 1,996,409 | 703,412 | +11.8 % | +9.3 % | −1.2 % | −1.4 % | −3.4 % |
| Colour tables | colour-tables (2) | 8 | 1,255,894 | 356,127 | +34.1 % | +13.8 % | −11.1 % | −10.6 % | −13.8 % |
| HDR, EXR | hdr-exr | 9 | 1,323,557 | 1,140,047 | +2.2 % | +2.0 % | −0.7 % | −2.5 % | −4.3 % |
| HDR, EXR | hdr-exr (2) | 1 | 1,463,672 | 917,563 | +25.2 % | +14.1 % | −9.9 % | −5.2 % | −15.4 % |
| PCX, SGI | pcx-sgi | 5 | 1,233,351 | 69,968 | +23.0 % | +15.8 % | +1.9 % | −1.1 % | −14.5 % |
| PCX, SGI | pcx-sgi (2) | 5 | 1,866,790 | 951,175 | +21.4 % | +10.8 % | −11.9 % | −11.9 % | −14.3 % |
| JPEG | jpeg | 12 | 2,344,180 | 2,302,120 | +0.6 % | −0.2 % | −2.1 % | −21.2 % | −23.2 % |
| JPEG | jpeg (2) | 12 | 2,520,006 | 2,080,427 | +4.9 % | −2.3 % | −5.6 % | −22.6 % | −23.9 % |
| Camera RAW | camera-raw | 4 | 14,856,441 | 11,410,172 | +9.2 % | −2.9 % | −5.0 % | −13.6 % | −14.1 % |
| Camera RAW | camera-raw (2) | 4 | 11,808,228 | 11,028,381 | +2.3 % | −2.1 % | −2.2 % | −5.0 % | −5.0 % |
| TGA | tga | 40 | 2,087,389 | 190,503 | +59.4 % | +24.5 % | −1.4 % | −4.9 % | −17.7 % |
| TGA | tga (2) | 21 | 2,144,904 | 545,199 | +35.2 % | +14.7 % | −3.6 % | −4.5 % | −16.5 % |
| TIFF | tiff | 13 | 2,213,902 | 263,246 | +17.8 % | +17.1 % | +3.1 % | same | −11.4 % |
| TIFF | tiff (2) | 9 | 4,225,122 | 1,266,151 | +18.5 % | +11.8 % | −3.5 % | −1.6 % | −8.5 % |
| WebP | webp | 23 | 2,094,264 | 2,022,935 | same | +0.7 % | +0.4 % | −0.1 % | −0.1 % |
| WebP | webp (2) | 13 | 1,233,214 | 1,227,372 | same | −0.1 % | −0.1 % | −0.1 % | −0.1 % |
| JPEG 2000 | jpeg-2000 | 40 | 1,062,004 | 865,947 | +0.5 % | −0.3 % | +1.6 % | +1.6 % | +1.6 % |
| JPEG 2000 | jpeg-2000 (2) | 33 | 925,246 | 817,752 | −0.1 % | +0.1 % | −0.1 % | −0.1 % | −0.1 % |
| PPM, PGM | ppm | 2 | 245,790 | 54,346 | +40.5 % | +33.7 % | +1.8 % | −1.2 % | −15.0 % |

</details>

<details>
<summary><b>Other text (JSON, XML, logs)</b>, 24 kinds: 6 % smaller than 7-Zip Ultra at Balanced</summary>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/kinds/other-text-json-xml-logs-dark.svg">
  <img alt="Other text (JSON, XML, logs). The table below has the numbers." src="images/kinds/other-text-json-xml-logs-light.svg">
</picture>

| Kind | Folder | Files | Bytes | 7-Zip Ultra | zstd | Fast | Balanced | Maximum | Ultra |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Base64, hexadecimal | base64-hex | 6 | 1,425,112 | 409,376 | +22.9 % | +16.9 % | −25.1 % | −26.8 % | −35.4 % |
| Base64, hexadecimal | base64-hex (2) | 4 | 1,341,978 | 506,576 | +15.4 % | +11.2 % | −33.2 % | −34.7 % | −40.3 % |
| XAML, RESX | resx-xaml | 40 | 469,625 | 46,236 | +21.5 % | −1.8 % | −6.0 % | −6.3 % | −22.0 % |
| XAML, RESX | resx-xaml (2) | 40 | 514,259 | 172,193 | +6.9 % | +0.2 % | −41.5 % | −41.5 % | −52.2 % |
| XML | xml | 16 | 1,230,078 | 85,731 | +37.2 % | +1.1 % | −13.8 % | −14.0 % | −32.7 % |
| XML | xml (2) | 39 | 1,241,591 | 148,512 | +26.7 % | +3.8 % | −3.5 % | −3.7 % | −21.7 % |
| Certificates, signatures | certificates | 5 | 1,287,647 | 434,975 | +9.6 % | +55.9 % | −6.7 % | −12.8 % | −13.0 % |
| Certificates, signatures | certificates (2) | 33 | 146,029 | 74,527 | +6.6 % | +2.0 % | −8.3 % | −8.3 % | −12.4 % |
| Drawings (SVG) | svg | 40 | 559,972 | 167,890 | +25.0 % | +5.6 % | −4.6 % | −4.8 % | −20.7 % |
| Drawings (SVG) | svg (2) | 23 | 1,316,720 | 241,838 | +16.7 % | +16.4 % | −10.1 % | −12.6 % | −25.0 % |
| Windows policies (ADMX) | policies | 40 | 1,178,557 | 119,913 | +30.5 % | +2.1 % | −6.0 % | −6.4 % | −21.4 % |
| Windows policies (ADMX) | policies (2) | 40 | 708,899 | 44,273 | +42.2 % | +1.2 % | −8.0 % | −8.2 % | −31.6 % |
| reStructuredText, AsciiDoc | rst-adoc | 40 | 369,715 | 71,920 | +25.4 % | −3.1 % | −7.9 % | −8.3 % | −19.5 % |
| reStructuredText, AsciiDoc | rst-adoc (2) | 40 | 209,024 | 54,584 | +18.0 % | −3.8 % | −6.0 % | −6.4 % | −16.3 % |
| Protocol buffers, text | protobuf-text | 40 | 338,457 | 65,530 | +21.7 % | −2.3 % | −6.8 % | −7.2 % | −20.3 % |
| XML schemas | schemas | 30 | 1,234,870 | 80,798 | +34.3 % | +7.9 % | −7.9 % | −7.9 % | −31.9 % |
| XML schemas | schemas (2) | 40 | 780,098 | 47,802 | +38.9 % | +7.7 % | −5.5 % | −6.0 % | −29.7 % |
| Logs of servers | server-logs | 4 | 1,598,013 | 111,873 | +36.5 % | +13.2 % | −7.6 % | −7.8 % | −35.0 % |
| Logs of servers | server-logs (2) | 4 | 1,691,495 | 128,894 | +33.1 % | +16.3 % | −4.4 % | −4.7 % | −35.4 % |
| Markdown | markdown | 40 | 502,021 | 137,831 | +17.5 % | −3.8 % | −6.6 % | −7.0 % | −16.0 % |
| Markdown | markdown (2) | 40 | 254,012 | 67,037 | +17.4 % | −1.2 % | −3.8 % | −4.1 % | −15.2 % |
| Text in UTF-16 | text-utf-16 | 23 | 1,762,594 | 145,387 | +53.9 % | +17.5 % | −4.9 % | −5.4 % | −15.7 % |
| Text in UTF-16 | text-utf-16 (2) | 12 | 1,372,008 | 135,915 | +51.6 % | +11.6 % | −5.2 % | −5.6 % | −27.8 % |
| YAML | yaml | 40 | 668,320 | 88,058 | +34.9 % | +5.9 % | −4.7 % | −5.2 % | −20.7 % |
| YAML | yaml (2) | 40 | 802,726 | 70,039 | +37.9 % | +10.2 % | −4.7 % | −5.1 % | −28.1 % |
| Translations (.po) | translations-po | 18 | 522,525 | 56,738 | +41.1 % | +15.7 % | −4.7 % | −5.0 % | −21.1 % |
| Translations (.po) | translations-po (2) | 3 | 92,626 | 18,889 | +21.9 % | +3.0 % | −2.2 % | −2.5 % | −15.3 % |
| Other languages, UTF-8 | text-foreign-utf-8 | 12 | 191,538 | 37,337 | +31.5 % | +5.4 % | −1.7 % | −2.0 % | −20.9 % |
| Other languages, UTF-8 | text-foreign-utf-8 (2) | 12 | 516,139 | 93,224 | +30.1 % | +6.1 % | −4.7 % | −4.7 % | −28.7 % |
| Logs of programs | logs | 8 | 1,317,762 | 64,771 | +48.6 % | +32.5 % | −11.9 % | −11.7 % | −53.0 % |
| Logs of programs | logs (2) | 8 | 1,809,430 | 119,697 | +67.8 % | +44.8 % | +7.3 % | +5.0 % | −33.0 % |
| Plain text | plain-text | 27 | 1,291,157 | 227,487 | +24.1 % | +3.0 % | −2.6 % | −3.0 % | −16.1 % |
| Plain text | plain-text (2) | 25 | 1,272,632 | 217,837 | +35.5 % | +22.6 % | −2.6 % | −2.9 % | −21.2 % |
| Settings (INI, INF) | ini-inf | 40 | 566,440 | 95,383 | +25.0 % | −0.5 % | −4.6 % | −4.9 % | −18.2 % |
| Settings (INI, INF) | ini-inf (2) | 40 | 1,184,058 | 193,672 | +26.0 % | +6.8 % | +0.2 % | −0.1 % | −18.3 % |
| 3D scenes (USD) | usd | 5 | 77,556 | 15,857 | +17.1 % | +1.7 % | −1.8 % | −2.1 % | −15.7 % |
| JSON | json | 35 | 1,319,083 | 196,756 | +26.6 % | +5.1 % | −1.5 % | −1.7 % | −19.2 % |
| JSON | json (2) | 35 | 1,231,389 | 179,771 | +25.8 % | +10.2 % | −0.6 % | −1.0 % | −15.7 % |
| TOML, lock files | toml-lock | 40 | 358,044 | 59,600 | +20.5 % | −0.7 % | −3.6 % | −3.9 % | −20.1 % |
| TOML, lock files | toml-lock (2) | 30 | 308,498 | 39,059 | +19.0 % | +2.4 % | +3.1 % | +3.1 % | −12.0 % |
| Other languages, old encodings | text-old-encodings | 12 | 184,885 | 36,905 | +30.3 % | +5.4 % | −1.0 % | −1.4 % | −19.0 % |
| Other languages, old encodings | text-old-encodings (2) | 12 | 541,303 | 93,201 | +32.7 % | +13.0 % | +0.5 % | +0.5 % | −22.8 % |
| LaTeX | latex | 5 | 689,115 | 676,086 | +1.0 % | −0.4 % | −0.4 % | −0.4 % | −0.4 % |
| LaTeX | latex (2) | 5 | 776,539 | 671,192 | +3.4 % | +2.3 % | −0.1 % | −0.1 % | −2.2 % |
| CSV, TSV | csv | 29 | 1,239,697 | 344,203 | +23.8 % | +12.7 % | +5.4 % | +4.9 % | −8.4 % |
| CSV, TSV | csv (2) | 33 | 1,239,563 | 195,781 | +35.7 % | +9.0 % | −2.4 % | −2.8 % | −27.4 % |

</details>

<details>
<summary><b>Databases, science, maps</b>, 16 kinds: 6 % smaller than 7-Zip Ultra at Balanced</summary>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/kinds/databases-science-maps-dark.svg">
  <img alt="Databases, science, maps. The table below has the numbers." src="images/kinds/databases-science-maps-light.svg">
</picture>

| Kind | Folder | Files | Bytes | 7-Zip Ultra | zstd | Fast | Balanced | Maximum | Ultra |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Elevation | elevation | 2 | 1,279,110 | 539,353 | +26.0 % | −27.3 % | −53.2 % | −53.9 % | −53.9 % |
| Elevation | elevation (2) | 3 | 1,518,898 | 510,336 | +30.1 % | −18.0 % | −34.9 % | −35.5 % | −37.2 % |
| NumPy | numpy | 7 | 1,243,132 | 373,466 | +14.2 % | +10.1 % | −6.4 % | −11.3 % | −11.2 % |
| NumPy | numpy (2) | 12 | 875,719 | 558,109 | +5.8 % | +4.4 % | −19.7 % | −21.3 % | −26.1 % |
| Fields of numbers (.fits, .mat) | float-fields | 24 | 2,197,917 | 1,210,913 | +37.0 % | −22.5 % | −22.7 % | −31.6 % | −31.6 % |
| Fields of numbers (.fits, .mat) | float-fields (2) | 15 | 55,083 | 6,346 | +10.9 % | −0.9 % | −1.9 % | −1.7 % | −8.6 % |
| Sequencing | sequencing | 5 | 1,314,606 | 155,559 | +30.0 % | +15.4 % | −3.9 % | −4.3 % | −21.1 % |
| Sequencing | sequencing (2) | 3 | 1,279,552 | 348,044 | +13.7 % | +5.0 % | −12.9 % | −14.7 % | −29.6 % |
| OpenStreetMap | maps-osm | 2 | 1,526,624 | 684,706 | +5.5 % | +2.0 % | −7.6 % | −12.1 % | −23.4 % |
| OpenStreetMap | maps-osm (2) | 3 | 1,528,470 | 677,275 | +5.4 % | +1.7 % | −6.7 % | −10.4 % | −21.6 % |
| Neural networks (ONNX) | neural-onnx | 6 | 5,644,250 | 4,881,157 | +1.3 % | +0.8 % | −7.0 % | −7.2 % | −7.3 % |
| Neural networks (ONNX) | neural-onnx (2) | 7 | 4,683,384 | 3,463,113 | +2.2 % | +2.4 % | −5.4 % | −5.7 % | −6.3 % |
| Neural networks, others | neural-others | 5 | 2,133,549 | 1,960,377 | +0.8 % | −0.5 % | −7.6 % | −7.8 % | −7.9 % |
| Neural networks, others | neural-others (2) | 1 | 37,094 | 10,906 | +10.8 % | −1.8 % | −3.8 % | −3.8 % | −13.1 % |
| HDF5 | hdf5 | 2 | 2,104,981 | 1,019,799 | same | same | −1.2 % | −1.3 % | −1.6 % |
| HDF5 | hdf5 (2) | 2 | 2,220,132 | 1,851,401 | +0.8 % | −0.2 % | −9.1 % | −10.7 % | −10.7 % |
| Files called .bin | bin-of-any-kind | 18 | 4,206,540 | 2,027,957 | +8.8 % | +2.1 % | −2.7 % | −4.8 % | −7.9 % |
| Files called .bin | bin-of-any-kind (2) | 19 | 5,397,565 | 3,263,263 | +3.6 % | −2.9 % | −6.0 % | −7.7 % | −8.5 % |
| Genomes | genomes | 4 | 1,654,622 | 364,292 | +19.7 % | +18.2 % | +2.3 % | +0.6 % | −13.7 % |
| Genomes | genomes (2) | 3 | 1,407,971 | 304,873 | +24.3 % | +7.6 % | −4.7 % | −4.2 % | −18.8 % |
| Recorded network traffic | network-captures | 3 | 1,353,449 | 1,265,300 | −0.3 % | −1.0 % | −1.0 % | −0.6 % | −0.6 % |
| Recorded network traffic | network-captures (2) | 2 | 499,910 | 468,863 | −0.1 % | −0.8 % | −0.8 % | −0.3 % | −0.3 % |
| Files called .dat | dat-of-any-kind | 11 | 4,340,260 | 830,825 | +23.8 % | +18.4 % | +4.0 % | −3.8 % | −19.2 % |
| Files called .dat | dat-of-any-kind (2) | 33 | 4,397,609 | 1,309,950 | +12.2 % | +2.5 % | −2.3 % | −2.2 % | −7.2 % |
| Parquet | parquet | 2 | 1,987,973 | 1,320,870 | +18.7 % | +20.1 % | +8.4 % | −4.2 % | −9.4 % |
| Parquet | parquet (2) | 3 | 1,152,652 | 832,163 | +5.9 % | +3.5 % | −3.2 % | −2.6 % | −8.1 % |
| Maps (shapefiles) | maps-shapes | 3 | 1,900,000 | 381,712 | +41.4 % | +2.4 % | −12.0 % | −8.3 % | −21.7 % |
| Maps (shapefiles) | maps-shapes (2) | 3 | 2,087,042 | 436,634 | +49.9 % | +58.0 % | +21.9 % | −0.1 % | +0.1 % |
| SQLite, of programs | sqlite | 2 | 2,415,616 | 261,383 | +38.5 % | +31.9 % | +9.1 % | −2.4 % | −37.0 % |
| SQLite, large tables | sqlite-made | 1 | 2,453,504 | 591,206 | +34.3 % | +29.6 % | +8.0 % | −1.0 % | −23.0 % |
| SQLite, large tables | sqlite-made (2) | 1 | 2,519,040 | 396,308 | +45.6 % | +54.9 % | +27.0 % | −4.0 % | −29.7 % |

</details>

<details>
<summary><b>Games and 3D</b>, 13 kinds: 6 % smaller than 7-Zip Ultra at Balanced</summary>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/kinds/games-and-3d-dark.svg">
  <img alt="Games and 3D. The table below has the numbers." src="images/kinds/games-and-3d-light.svg">
</picture>

| Kind | Folder | Files | Bytes | 7-Zip Ultra | zstd | Fast | Balanced | Maximum | Ultra |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| FBX | fbx | 8 | 2,516,592 | 2,264,037 | +2.7 % | +1.8 % | −27.1 % | −30.8 % | −35.6 % |
| FBX | fbx (2) | 12 | 1,280,474 | 366,358 | +10.6 % | +9.7 % | −30.6 % | −42.0 % | −49.2 % |
| Old games, models and maps | old-models-maps | 40 | 793,597 | 52,451 | +23.7 % | +13.3 % | −37.3 % | −37.4 % | −44.6 % |
| Old games, models and maps | old-models-maps (2) | 4 | 151,622 | 12,858 | +33.6 % | +1.4 % | −6.2 % | −6.3 % | −30.1 % |
| Data of games (.pak) | game-paks | 6 | 2,266,093 | 1,557,782 | +6.3 % | +4.2 % | −18.0 % | −19.9 % | −29.1 % |
| Data of games (.pak) | game-paks (2) | 5 | 2,126,389 | 1,403,783 | +6.5 % | +4.5 % | −2.8 % | −3.0 % | −6.2 % |
| Materials (MaterialX, OSL) | materials | 37 | 739,980 | 49,054 | +50.7 % | +2.8 % | −12.8 % | −13.2 % | −40.5 % |
| Materials (MaterialX, OSL) | materials (2) | 8 | 63,063 | 7,427 | +29.5 % | +4.9 % | −5.7 % | −5.7 % | −26.2 % |
| Unreal, assets | unreal-assets | 37 | 3,603,680 | 1,427,117 | +12.2 % | +8.9 % | +3.9 % | −2.5 % | −4.8 % |
| Unreal, assets | unreal-assets (2) | 14 | 3,356,531 | 1,860,973 | +4.2 % | +3.1 % | −15.6 % | −23.1 % | −25.9 % |
| Effects | effects | 40 | 324,662 | 22,101 | +39.1 % | +8.3 % | −4.8 % | −5.4 % | −15.0 % |
| Effects | effects (2) | 37 | 271,023 | 18,072 | +34.2 % | +8.2 % | −7.7 % | −7.9 % | −15.6 % |
| Meshes (STL, PLY, glTF) | meshes | 40 | 281,132 | 88,148 | +7.8 % | +4.5 % | +0.3 % | +0.3 % | −3.9 % |
| Blender | blender | 6 | 1,515,765 | 1,360,802 | +2.0 % | +0.9 % | +0.8 % | +0.7 % | +0.7 % |
| Blender | blender (2) | 5 | 2,500,658 | 2,352,619 | +2.7 % | +0.9 % | +0.9 % | +0.9 % | +0.9 % |
| Trackmania | trackmania | 22 | 1,247,584 | 1,157,654 | +1.2 % | +3.3 % | +1.7 % | −3.3 % | −3.9 % |
| Trackmania | trackmania (2) | 25 | 1,292,031 | 1,214,785 | +1.6 % | +3.3 % | same | −4.5 % | −6.6 % |
| Unity | unity-assets | 5 | 1,301,084 | 156,120 | +42.2 % | +34.7 % | −0.5 % | −2.7 % | −20.5 % |
| Unity | unity-assets (2) | 2 | 2,097,152 | 490,000 | +27.0 % | +22.0 % | +7.4 % | −0.7 % | −19.6 % |
| Unreal, maps | unreal-maps | 14 | 1,246,085 | 192,939 | +22.4 % | +23.9 % | +8.9 % | −1.1 % | −7.4 % |
| Unreal, maps | unreal-maps (2) | 3 | 1,541,408 | 785,635 | +13.0 % | +3.9 % | +0.4 % | −4.6 % | −7.6 % |
| Textures (DDS) | dds | 15 | 3,205,400 | 1,282,355 | +29.1 % | +8.5 % | −1.6 % | −3.1 % | −12.5 % |
| Textures (DDS) | dds (2) | 11 | 2,347,592 | 77,884 | +35.6 % | +20.6 % | +12.1 % | +0.5 % | −7.6 % |
| Levels of games | game-levels | 7 | 2,202,920 | 544,715 | +34.6 % | +30.2 % | +9.3 % | +1.0 % | −11.7 % |
| Levels of games | game-levels (2) | 7 | 2,511,200 | 741,525 | +34.1 % | +26.8 % | +6.2 % | +1.0 % | −11.2 % |

</details>

<details>
<summary><b>Source code</b>, 30 kinds: 4 % smaller than 7-Zip Ultra at Balanced</summary>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/kinds/source-code-dark.svg">
  <img alt="Source code. The table below has the numbers." src="images/kinds/source-code-light.svg">
</picture>

| Kind | Folder | Files | Bytes | 7-Zip Ultra | zstd | Fast | Balanced | Maximum | Ultra |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Fortran | fortran | 4 | 709,902 | 16,091 | +54.0 % | +39.6 % | −12.6 % | −13.1 % | −47.0 % |
| CSS, SCSS | css | 40 | 1,160,816 | 162,000 | +33.7 % | −1.0 % | −9.4 % | −9.8 % | −30.0 % |
| CSS, SCSS | css (2) | 40 | 928,675 | 173,179 | +20.0 % | +2.8 % | −10.6 % | −10.9 % | −24.9 % |
| Shaders | shaders | 40 | 702,931 | 213,886 | +12.1 % | +0.4 % | −17.3 % | −20.8 % | −31.5 % |
| Shaders | shaders (2) | 32 | 246,540 | 35,139 | +31.0 % | +7.9 % | −1.6 % | −2.0 % | −20.7 % |
| HTML | html | 27 | 1,241,477 | 221,975 | +25.4 % | +0.1 % | −5.7 % | −6.1 % | −19.6 % |
| HTML | html (2) | 30 | 1,324,086 | 243,797 | +21.7 % | +5.0 % | −10.2 % | −10.5 % | −24.8 % |
| Visual Basic | basic | 30 | 913,122 | 106,646 | +26.6 % | +3.2 % | −4.4 % | −4.9 % | −23.5 % |
| Visual Basic | basic (2) | 18 | 452,605 | 63,737 | +26.2 % | −2.7 % | −6.0 % | −6.1 % | −9.6 % |
| C++, headers | cpp-headers | 40 | 1,123,520 | 169,820 | +32.8 % | +4.1 % | −5.0 % | −5.5 % | −23.7 % |
| C++, headers | cpp-headers (2) | 32 | 1,323,031 | 76,224 | +39.0 % | +10.4 % | −4.9 % | −5.2 % | −26.5 % |
| Shell, PowerShell, batch files | shell | 40 | 447,500 | 124,907 | +18.8 % | +2.4 % | −7.1 % | −7.4 % | −16.6 % |
| Shell, PowerShell, batch files | shell (2) | 40 | 432,772 | 91,420 | +20.2 % | +1.1 % | −2.7 % | −2.9 % | −14.8 % |
| Python | python | 40 | 503,770 | 105,656 | +24.5 % | −0.2 % | −5.6 % | −5.9 % | −21.4 % |
| Python | python (2) | 40 | 512,450 | 103,674 | +23.3 % | +1.8 % | −3.6 % | −4.1 % | −18.7 % |
| CMake, make | cmake-make | 40 | 283,811 | 60,986 | +21.3 % | −2.4 % | −7.2 % | −7.6 % | −20.2 % |
| CMake, make | cmake-make (2) | 24 | 241,311 | 100,206 | +9.5 % | −0.2 % | −1.1 % | −1.2 % | −5.8 % |
| Rust | rust | 40 | 638,199 | 108,536 | +26.4 % | +1.9 % | −4.8 % | −5.2 % | −22.2 % |
| Rust | rust (2) | 40 | 489,755 | 89,588 | +27.8 % | +3.1 % | −3.5 % | −3.9 % | −22.1 % |
| Scripts for Vim, Emacs | editor-scripts | 40 | 1,103,165 | 167,712 | +28.4 % | +3.5 % | −4.7 % | −5.2 % | −22.5 % |
| Scripts for Vim, Emacs | editor-scripts (2) | 40 | 1,214,010 | 166,713 | +31.7 % | +4.1 % | −3.6 % | −4.0 % | −23.7 % |
| Interfaces (IDL, GIR) | interface-lists | 14 | 1,285,811 | 170,119 | +26.4 % | +13.9 % | −8.3 % | −8.5 % | −25.7 % |
| Interfaces (IDL, GIR) | interface-lists (2) | 40 | 631,889 | 69,768 | +22.5 % | +9.7 % | +0.2 % | +0.2 % | −16.6 % |
| Java | java | 40 | 531,012 | 86,591 | +27.5 % | +4.7 % | −4.9 % | −4.9 % | −22.5 % |
| Java | java (2) | 40 | 519,398 | 83,743 | +27.7 % | +5.1 % | −3.0 % | −3.5 % | −21.9 % |
| Source maps (.map) | source-maps | 12 | 1,289,895 | 172,624 | +36.9 % | +21.8 % | −0.6 % | −2.3 % | −20.4 % |
| Source maps (.map) | source-maps (2) | 40 | 264,097 | 46,011 | +30.1 % | +6.8 % | −7.0 % | −7.0 % | −20.0 % |
| SQL | sql | 26 | 723,331 | 36,695 | +39.1 % | +9.8 % | −5.8 % | −6.1 % | −28.8 % |
| SQL | sql (2) | 16 | 113,856 | 11,423 | +28.5 % | +8.4 % | −0.8 % | −0.9 % | −20.3 % |
| JavaScript | javascript | 28 | 1,736,890 | 433,852 | +22.7 % | +18.8 % | −4.4 % | −5.1 % | −19.8 % |
| JavaScript | javascript (2) | 29 | 1,244,078 | 283,138 | +24.4 % | +7.1 % | −2.1 % | −2.4 % | −14.1 % |
| C, headers | c-headers | 40 | 942,567 | 125,600 | +31.2 % | +4.2 % | −4.3 % | −4.7 % | −25.1 % |
| C, headers | c-headers (2) | 40 | 265,946 | 47,360 | +23.8 % | +3.4 % | −2.1 % | −2.4 % | −19.7 % |
| C | c | 40 | 805,197 | 133,750 | +26.7 % | +3.7 % | −4.1 % | −4.5 % | −22.1 % |
| C | c (2) | 40 | 349,145 | 64,046 | +32.7 % | +4.2 % | −2.0 % | −2.4 % | −24.6 % |
| Perl | perl | 40 | 656,884 | 139,022 | +26.9 % | +4.8 % | −2.7 % | −3.1 % | −21.1 % |
| Perl | perl (2) | 32 | 1,364,188 | 148,229 | +44.9 % | +16.1 % | −3.1 % | −3.6 % | −24.4 % |
| Go | go | 40 | 385,575 | 95,644 | +21.1 % | +2.1 % | −3.1 % | −3.5 % | −18.1 % |
| Go | go (2) | 40 | 437,603 | 89,990 | +23.3 % | +3.2 % | −2.2 % | −2.5 % | −18.1 % |
| Tcl, Lua | tcl-lua | 40 | 818,576 | 173,025 | +24.6 % | −0.2 % | −6.0 % | −6.4 % | −21.5 % |
| Tcl, Lua | tcl-lua (2) | 35 | 239,480 | 40,964 | +25.8 % | +4.0 % | +1.4 % | +0.9 % | −15.8 % |
| TypeScript | typescript | 40 | 311,994 | 54,257 | +22.4 % | +2.1 % | −3.6 % | −4.1 % | −20.6 % |
| TypeScript | typescript (2) | 4 | 45,813 | 11,546 | +13.8 % | +2.6 % | −1.0 % | −0.9 % | −16.2 % |
| C++ | cpp | 40 | 577,240 | 105,059 | +24.1 % | +4.4 % | −2.8 % | −3.2 % | −21.1 % |
| C++ | cpp (2) | 40 | 428,305 | 61,517 | +24.7 % | +6.4 % | −1.1 % | −1.4 % | −19.2 % |
| Assembler | assembler | 40 | 530,512 | 71,070 | +33.5 % | +13.1 % | +2.0 % | +1.6 % | −22.9 % |
| Assembler | assembler (2) | 29 | 1,346,016 | 85,553 | +58.3 % | +33.1 % | −4.4 % | −4.8 % | −28.0 % |
| QML | qml | 40 | 144,932 | 12,182 | +37.6 % | +17.6 % | +0.5 % | +0.5 % | −18.2 % |
| QML | qml (2) | 40 | 205,378 | 28,517 | +29.9 % | +5.3 % | −2.8 % | −3.4 % | −19.6 % |
| Kotlin, Swift, Gradle | kotlin-swift | 33 | 177,900 | 39,255 | +20.5 % | +2.9 % | −2.4 % | −2.8 % | −17.7 % |
| Kotlin, Swift, Gradle | kotlin-swift (2) | 8 | 50,281 | 12,047 | +14.2 % | +3.9 % | +0.1 % | −0.2 % | −15.1 % |
| CUDA, OpenCL | gpu-code | 40 | 558,790 | 67,627 | +29.5 % | +4.9 % | −3.8 % | −4.1 % | −22.7 % |
| CUDA, OpenCL | gpu-code (2) | 13 | 295,689 | 35,413 | +31.3 % | +6.7 % | +2.1 % | +1.8 % | −19.1 % |
| C# | csharp | 40 | 595,573 | 86,390 | +27.7 % | +7.8 % | −2.1 % | −2.5 % | −23.8 % |
| C# | csharp (2) | 40 | 152,778 | 28,727 | +22.0 % | +8.3 % | +0.7 % | +0.3 % | −17.7 % |
| Project files of Visual Studio | build-files | 40 | 335,592 | 35,669 | +16.8 % | −0.9 % | −1.7 % | −2.0 % | −18.2 % |
| Project files of Visual Studio | build-files (2) | 40 | 992,975 | 100,012 | +25.3 % | +10.6 % | +0.4 % | +0.1 % | −21.3 % |
| Templates for code | templates | 40 | 210,729 | 18,153 | +24.8 % | +8.5 % | +0.6 % | +0.3 % | −15.0 % |
| Templates for code | templates (2) | 40 | 106,563 | 14,971 | +22.7 % | +6.2 % | +0.6 % | +0.3 % | −13.1 % |

</details>

<details>
<summary><b>Windows and Linux programs</b>, 16 kinds: 1 % larger than 7-Zip Ultra at Balanced</summary>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/kinds/windows-and-linux-programs-dark.svg">
  <img alt="Windows and Linux programs. The table below has the numbers." src="images/kinds/windows-and-linux-programs-light.svg">
</picture>

| Kind | Folder | Files | Bytes | 7-Zip Ultra | zstd | Fast | Balanced | Maximum | Ultra |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Firmware (.efi) | firmware-efi | 1 | 3,422,368 | 1,505,115 | +24.6 % | −10.3 % | −15.9 % | −21.2 % | −28.0 % |
| Extensions for Python | python-extensions | 10 | 1,291,256 | 329,992 | +28.1 % | −6.1 % | −14.1 % | −30.3 % | −37.4 % |
| Extensions for Python | python-extensions (2) | 9 | 1,474,064 | 450,979 | +27.6 % | −2.9 % | −13.0 % | −19.7 % | −27.5 % |
| Windows drivers | drivers | 10 | 1,246,712 | 462,450 | +26.3 % | −5.3 % | −12.3 % | −17.9 % | −25.3 % |
| Windows drivers | drivers (2) | 5 | 1,490,656 | 391,650 | +42.7 % | −3.5 % | −8.9 % | −14.6 % | −21.8 % |
| Windows libraries, 64 bits | dll-x64 | 8 | 3,155,000 | 949,081 | +40.9 % | +0.5 % | −7.2 % | −15.3 % | −23.9 % |
| Windows libraries, 64 bits | dll-x64 (2) | 10 | 3,720,961 | 1,292,954 | +33.6 % | −0.9 % | −8.8 % | −14.1 % | −21.3 % |
| Windows libraries, 32 bits | dll-x86 | 8 | 2,230,592 | 780,199 | +38.4 % | +4.7 % | −3.8 % | −10.6 % | −16.8 % |
| Windows libraries, 32 bits | dll-x86 (2) | 7 | 2,345,064 | 783,465 | +34.8 % | +4.2 % | −10.0 % | −15.9 % | −24.4 % |
| Linux libraries, 64 bits | so-x64 | 14 | 1,258,096 | 231,083 | +42.4 % | +20.5 % | +2.2 % | −9.9 % | −23.5 % |
| Linux libraries, 64 bits | so-x64 (2) | 7 | 1,242,008 | 290,257 | +42.5 % | +9.2 % | −5.1 % | −11.7 % | −25.4 % |
| Windows programs (.exe) | exe | 6 | 2,114,576 | 712,680 | +35.1 % | +7.1 % | −3.7 % | −14.5 % | −20.9 % |
| Windows programs (.exe) | exe (2) | 7 | 2,254,840 | 694,579 | +37.4 % | +11.9 % | +2.1 % | −13.8 % | −20.5 % |
| Extensions for Node.js | node-extensions | 9 | 1,497,528 | 362,356 | +25.7 % | +16.7 % | +5.1 % | −17.6 % | −22.5 % |
| Extensions for Node.js | node-extensions (2) | 7 | 1,817,432 | 551,460 | +35.8 % | +14.7 % | +0.6 % | −9.4 % | −19.3 % |
| Object files, Linux | elf-objects (2) | 8 | 20,944 | 3,553 | +21.4 % | +13.8 % | +5.5 % | +5.5 % | +0.2 % |
| .NET libraries | dll-dotnet | 13 | 2,106,048 | 596,277 | +30.6 % | +25.5 % | +6.2 % | −0.5 % | −15.8 % |
| .NET libraries | dll-dotnet (2) | 8 | 2,354,104 | 459,580 | +36.3 % | +36.2 % | +7.8 % | −0.5 % | −21.8 % |
| Type libraries (.winmd) | type-libraries | 30 | 1,539,464 | 364,090 | +39.0 % | +30.0 % | +8.9 % | −0.5 % | −14.8 % |
| Type libraries (.winmd) | type-libraries (2) | 17 | 1,480,544 | 277,189 | +36.2 % | +26.0 % | +9.2 % | +0.4 % | −16.7 % |
| Debug symbols (.pdb) | debug-symbols | 16 | 2,195,756 | 510,497 | +37.8 % | +29.9 % | +12.4 % | +0.2 % | −11.1 % |
| Debug symbols (.pdb) | debug-symbols (2) | 11 | 2,120,044 | 587,077 | +18.1 % | +15.0 % | +5.9 % | −0.3 % | −6.9 % |
| Static libraries | static-libraries | 13 | 1,421,174 | 208,642 | +31.0 % | +24.3 % | +10.4 % | +0.2 % | −13.2 % |
| Static libraries | static-libraries (2) | 12 | 1,299,358 | 89,101 | +43.1 % | +37.2 % | +7.9 % | −1.8 % | −31.9 % |
| Linux libraries, 32 bits | so-x86 | 5 | 1,320,223 | 276,835 | +45.9 % | +16.4 % | +0.2 % | −7.2 % | −19.9 % |
| Linux libraries, 32 bits | so-x86 (2) | 15 | 1,343,308 | 347,482 | +32.3 % | +36.7 % | +19.1 % | −3.0 % | −12.3 % |
| Resources of programs | resources | 40 | 627,664 | 68,209 | +39.2 % | +9.6 % | +2.2 % | +2.1 % | −19.2 % |
| Resources of programs | resources (2) | 9 | 1,315,916 | 281,091 | +32.5 % | +37.8 % | +21.5 % | −0.2 % | −16.8 % |
| Object files, Windows | coff-objects | 7 | 1,281,505 | 193,218 | +32.6 % | +31.3 % | +13.1 % | +6.6 % | −13.3 % |
| Object files, Windows | coff-objects (2) | 26 | 1,347,696 | 273,455 | +32.2 % | +27.9 % | +12.6 % | +5.1 % | −17.2 % |

</details>

<details>
<summary><b>Fonts and translations</b>, 13 kinds: 4 % larger than 7-Zip Ultra at Balanced</summary>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/kinds/fonts-and-translations-dark.svg">
  <img alt="Fonts and translations. The table below has the numbers." src="images/kinds/fonts-and-translations-light.svg">
</picture>

| Kind | Folder | Files | Bytes | 7-Zip Ultra | zstd | Fast | Balanced | Maximum | Ultra |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Translations of Windows (.mui) | translations-mui | 26 | 1,240,784 | 293,781 | +21.9 % | +12.9 % | −6.4 % | −8.6 % | −18.1 % |
| Translations of Windows (.mui) | translations-mui (2) | 13 | 1,460,184 | 659,664 | +8.9 % | +8.4 % | −14.5 % | −17.4 % | −25.6 % |
| For the web (.woff) | woff | 28 | 1,293,996 | 1,288,934 | −0.1 % | +0.1 % | −3.7 % | −3.8 % | −5.2 % |
| For the web (.woff) | woff (2) | 36 | 1,591,237 | 1,578,153 | −0.1 % | +0.1 % | −6.5 % | −6.6 % | −8.6 % |
| Font metrics (.afm) | font-metrics | 40 | 648,922 | 84,341 | +65.5 % | +26.5 % | −1.9 % | −2.1 % | −32.8 % |
| Time zones | time-zones | 7 | 265,850 | 35,115 | +28.8 % | +6.3 % | +0.8 % | +0.4 % | −26.5 % |
| Time zones | time-zones (2) | 1 | 4,218 | 1,871 | +1.3 % | −4.5 % | −3.4 % | −3.1 % | −17.7 % |
| Collections (.ttc) | ttc | 2 | 2,097,152 | 916,512 | +16.6 % | +13.8 % | +3.3 % | +0.1 % | −6.9 % |
| Collections (.ttc) | ttc (2) | 2 | 2,097,152 | 1,070,419 | +13.9 % | +13.3 % | −3.3 % | −0.2 % | −6.7 % |
| Bitmap fonts | bitmap-fonts | 40 | 1,023,139 | 178,948 | +35.2 % | +10.8 % | same | −0.7 % | −8.0 % |
| Bitmap fonts | bitmap-fonts (2) | 9 | 154,544 | 70,687 | +17.5 % | +3.2 % | +0.7 % | +0.3 % | −9.3 % |
| Dictionaries for spelling | dictionaries | 19 | 2,120,243 | 685,291 | +36.8 % | +23.9 % | +6.3 % | +2.0 % | −25.7 % |
| Dictionaries for spelling | dictionaries (2) | 11 | 1,236,057 | 709,853 | +9.5 % | +10.9 % | −3.9 % | same | −10.1 % |
| Language models of Windows | language-models | 6 | 1,326,593 | 430,237 | +33.9 % | +32.5 % | −4.5 % | −1.7 % | −13.4 % |
| Language models of Windows | language-models (2) | 2 | 2,397,184 | 1,550,591 | +26.6 % | +14.8 % | +8.8 % | −2.7 % | −10.6 % |
| OpenType (.otf) | otf | 10 | 1,230,396 | 481,466 | +21.6 % | +27.0 % | +8.4 % | +0.3 % | −8.8 % |
| OpenType (.otf) | otf (2) | 2 | 1,439,732 | 982,547 | +15.3 % | +11.7 % | +2.6 % | −0.2 % | −12.3 % |
| Translations (.mo) | translations-mo | 11 | 1,355,172 | 294,307 | +37.0 % | +29.5 % | +6.5 % | −0.6 % | −9.9 % |
| Translations (.mo) | translations-mo (2) | 8 | 1,364,771 | 352,069 | +37.6 % | +32.5 % | +9.9 % | +3.5 % | −9.7 % |
| TrueType (.ttf) | ttf | 17 | 1,228,936 | 524,106 | +18.8 % | +22.1 % | +9.1 % | +0.8 % | −6.3 % |
| TrueType (.ttf) | ttf (2) | 7 | 1,268,523 | 580,716 | +17.6 % | +15.3 % | +12.3 % | +0.7 % | −7.8 % |
| Language tables (ICU, NLS) | locale-tables | 3 | 1,873,178 | 361,709 | +82.5 % | +77.2 % | +13.0 % | −0.1 % | −16.1 % |
| Language tables (ICU, NLS) | locale-tables (2) | 18 | 1,379,876 | 315,185 | +52.3 % | +50.6 % | +14.7 % | −3.8 % | −14.5 % |
| Translations of Qt (.qm) | translations-qm | 10 | 1,361,519 | 214,107 | +31.1 % | +63.5 % | +39.3 % | −0.1 % | −15.9 % |
| Translations of Qt (.qm) | translations-qm (2) | 18 | 1,237,198 | 184,883 | +31.7 % | +48.3 % | +26.3 % | +1.8 % | −1.4 % |

</details>

<details>
<summary><b>Video</b>, 6 kinds: 6 % larger than 7-Zip Ultra at Balanced</summary>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/kinds/video-dark.svg">
  <img alt="Video. The table below has the numbers." src="images/kinds/video-light.svg">
</picture>

| Kind | Folder | Files | Bytes | 7-Zip Ultra | zstd | Fast | Balanced | Maximum | Ultra |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| MP4, MOV | mp4 | 10 | 1,319,064 | 1,235,579 | +0.1 % | −0.1 % | same | −0.1 % | −0.1 % |
| MP4, MOV | mp4 (2) | 2 | 2,097,152 | 2,082,439 | −0.6 % | −0.6 % | −0.6 % | −0.6 % | −0.6 % |
| WebM, MKV | webm-mkv | 8 | 1,404,029 | 1,381,506 | +0.1 % | −0.4 % | −0.3 % | −0.3 % | −0.3 % |
| WebM, MKV | webm-mkv (2) | 4 | 2,790,341 | 2,119,442 | +0.1 % | −0.1 % | same | same | same |
| AVI | avi | 7 | 1,365,268 | 1,234,282 | +2.5 % | +0.8 % | +0.8 % | −1.3 % | −1.3 % |
| AVI | avi (2) | 2 | 2,097,152 | 1,994,884 | +3.9 % | +0.9 % | +0.9 % | −3.1 % | −3.1 % |
| For editing (MJPEG, MPEG-2) | edited-video | 5 | 2,403,132 | 1,416,130 | +4.5 % | +4.2 % | +3.4 % | −20.2 % | −20.5 % |
| For editing (MJPEG, MPEG-2) | edited-video (2) | 6 | 1,829,683 | 1,519,441 | +1.4 % | +2.0 % | −0.2 % | −9.7 % | −9.7 % |
| Bink, USM | bik | 2 | 1,249,684 | 1,070,369 | +6.1 % | +4.8 % | +4.8 % | same | +0.2 % |
| Bink, USM | bik (2) | 7 | 1,329,883 | 1,116,096 | +5.8 % | +4.3 % | +2.0 % | −0.4 % | −0.3 % |
| Not compressed (Y4M) | raw-video | 2 | 12,596,388 | 1,193,882 | +83.8 % | +105.0 % | +66.0 % | +12.7 % | +12.2 % |
| Not compressed (Y4M) | raw-video (2) | 4 | 10,062,462 | 2,538,532 | +45.7 % | +9.1 % | +8.9 % | −13.7 % | −13.9 % |

</details>

<details>
<summary><b>Programs for ARM, Java, web</b>, 14 kinds: 7 % larger than 7-Zip Ultra at Balanced</summary>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/kinds/programs-for-arm-java-web-dark.svg">
  <img alt="Programs for ARM, Java, web. The table below has the numbers." src="images/kinds/programs-for-arm-java-web-light.svg">
</picture>

| Kind | Folder | Files | Bytes | 7-Zip Ultra | zstd | Fast | Balanced | Maximum | Ultra |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Java modules | java-modules | 2 | 2,097,152 | 458,493 | +38.2 % | +25.3 % | +11.1 % | +2.4 % | −15.9 % |
| Java modules | java-modules (2) | 9 | 1,231,734 | 1,069,079 | same | +0.7 % | −36.7 % | −45.2 % | −56.0 % |
| macOS libraries | dylib | 14 | 2,911,608 | 739,457 | +31.4 % | +15.9 % | +2.3 % | −4.1 % | −14.1 % |
| macOS libraries | dylib (2) | 4 | 2,569,080 | 869,781 | +24.5 % | −3.9 % | −12.1 % | −17.1 % | −28.1 % |
| Python bytecode | python-bytecode (2) | 40 | 761,626 | 202,479 | +27.4 % | +12.3 % | +1.9 % | +1.4 % | −23.2 % |
| Java classes | java-classes | 178 | 1,239,391 | 281,464 | +35.7 % | +34.8 % | +2.7 % | +2.4 % | −18.4 % |
| Java classes | java-classes (2) | 200 | 1,223,164 | 325,507 | +34.8 % | +16.9 % | +2.7 % | +2.2 % | −23.1 % |
| ROMs, firmware | roms | 3 | 1,644,444 | 536,224 | +33.4 % | +31.0 % | +8.1 % | +3.4 % | −6.0 % |
| ROMs, firmware | roms (2) | 4 | 771,584 | 533,587 | +1.4 % | +1.5 % | +1.2 % | +0.2 % | −0.4 % |
| Android programs (.dex) | android-dex | 4 | 418,128 | 59,749 | +57.7 % | +44.9 % | +7.5 % | +3.5 % | −27.5 % |
| Android programs (.dex) | android-dex (2) | 1 | 5,024 | 2,535 | +16.1 % | +2.7 % | +2.5 % | +2.2 % | −11.1 % |
| Linux libraries, ARM, 32 bits | so-arm32 | 39 | 1,243,096 | 319,262 | +27.5 % | +11.1 % | −1.1 % | −1.3 % | −10.8 % |
| Linux libraries, ARM, 32 bits | so-arm32 (2) | 11 | 2,672,700 | 1,009,471 | +26.0 % | +33.5 % | +16.4 % | −1.0 % | −5.9 % |
| Rust libraries | rust-libraries | 20 | 1,249,067 | 364,902 | +28.4 % | +21.8 % | +4.5 % | −1.1 % | −16.7 % |
| Rust libraries | rust-libraries (2) | 14 | 1,374,061 | 415,666 | +26.1 % | +23.6 % | +11.6 % | +0.1 % | −7.9 % |
| Windows libraries, ARM64 | dll-arm64 | 8 | 1,530,600 | 342,314 | +43.4 % | +30.7 % | +15.5 % | +1.3 % | −11.8 % |
| Windows libraries, ARM64 | dll-arm64 (2) | 2 | 406,472 | 94,851 | +34.5 % | +17.6 % | +1.8 % | −5.9 % | −17.2 % |
| Catalogues of Windows (.cat) | signatures | 22 | 1,279,283 | 292,110 | +6.5 % | +26.5 % | +17.0 % | +0.3 % | −2.0 % |
| Catalogues of Windows (.cat) | signatures (2) | 13 | 1,369,268 | 420,701 | +6.1 % | +12.2 % | +8.4 % | +0.6 % | −4.8 % |
| Linux libraries, ARM64 | so-arm64 | 7 | 2,250,176 | 453,600 | +51.8 % | +31.9 % | +12.2 % | +0.3 % | −14.8 % |
| Linux libraries, ARM64 | so-arm64 (2) | 11 | 3,139,680 | 798,199 | +44.3 % | +33.7 % | +15.8 % | +0.5 % | −10.3 % |
| WebAssembly | webassembly | 10 | 2,873,588 | 787,181 | +34.3 % | +34.8 % | +17.2 % | +7.0 % | −7.3 % |
| WebAssembly | webassembly (2) | 7 | 2,174,321 | 501,272 | +31.6 % | +27.5 % | +18.1 % | +1.6 % | −16.5 % |
| Linux libraries, RISC-V | so-riscv | 2 | 1,897,336 | 713,912 | +45.0 % | +53.6 % | +38.2 % | −0.2 % | +0.5 % |
| Linux libraries, RISC-V | so-riscv (2) | 9 | 694,744 | 103,071 | +33.0 % | +27.9 % | +5.0 % | −2.7 % | −16.9 % |
| LLVM bitcode | llvm-bitcode | 2 | 626,216 | 143,056 | +21.8 % | +22.8 % | +7.6 % | −0.9 % | −9.3 % |
| LLVM bitcode | llvm-bitcode (2) | 4 | 1,524,384 | 311,565 | +19.2 % | +59.1 % | +42.4 % | −1.3 % | −5.2 % |

</details>
