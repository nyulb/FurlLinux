#!/bin/sh
# Builds CompressionAlgo (github.com/Dizzident/CompressionAlgo) as a program for Windows, for bench/compare.py. It has no licence: it is only measured,
# and nothing of it belongs in this repository. What is here only stands in for the calls of Linux that Windows does not have.
#
#     sh bench/compressionalgo/build.sh FOLDER
#
# FOLDER has its sources in `src`, libsais 2.12.3 (github.com/IlyaGrebnov/libsais) in `libsais` and Zstandard's `lib` in `zstd`. fast.exe is made in it, with
# version.txt beside it. The compiler is gcc for Windows (MinGW-w64); clang does not know a function that the sources use. The flags are those of
# its prototype/fast/bench.py. -muse-unaligned-vector-move: gcc for Windows does not keep the stack aligned for AVX, and without it the program crashes.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
cd "$1"
mkdir -p obj
flags="-O3 -march=native -Wa,-muse-unaligned-vector-move"
if [ ! -f obj/libzstd.a ]; then
    for f in zstd/common/*.c zstd/compress/*.c zstd/decompress/*.c; do gcc $flags -DZSTD_DISABLE_ASM -c "$f" -o "obj/$(basename "$f" .c).o" & done
    wait
    ar rcs obj/libzstd.a obj/*.o
fi
[ -f obj/libsais.obj ] || gcc $flags -fopenmp -DLIBSAIS_OPENMP -Ilibsais/include -c libsais/src/libsais.c -o obj/libsais.obj
gcc $flags -fopenmp -DLIBSAIS_OPENMP -D_FILE_OFFSET_BITS=64 -D__USE_MINGW_ANSI_STDIO=1 -w -include "$here/compat.h" "-I$here" -Ilibsais/include -Izstd \
    src/prototype/fast/fast.c obj/libsais.obj obj/libzstd.a -o fast.exe -static -lm -Wl,--stack,67108864
git -C src rev-parse --short HEAD > version.txt
