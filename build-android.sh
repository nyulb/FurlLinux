#!/bin/sh
# Builds the engine and `furl` for Android, from version 9 on. Needs Android's NDK (ANDROID_NDK_HOME, or the newest one below ~/Android/Sdk/ndk) and once
#   rustup target add aarch64-linux-android x86_64-linux-android
#
#   ./build-android.sh                      furl for phones, ARM64: target/aarch64-linux-android/release/furl
#   ./build-android.sh x86_64               ... for the emulator
#   ./build-android.sh aarch64 test --no-run -p furl-engine    any other command of cargo
set -eu
cd "$(dirname "$0")"
arch=${1:-aarch64}
[ $# -eq 0 ] || shift
ndk=${ANDROID_NDK_HOME:-$(ls -d "$HOME"/Android/Sdk/ndk/* 2>/dev/null | sort -V | tail -n 1)}
[ -d "$ndk" ] || { echo "Android's NDK is not there. ANDROID_NDK_HOME says where it is." >&2; exit 1; }
case $arch in aarch64 | x86_64) ;; *) echo "There is no furl for $arch, only for aarch64 and x86_64." >&2; exit 2 ;; esac
name=$(echo "$arch" | tr a-z A-Z)
export "CARGO_TARGET_${name}_LINUX_ANDROID_LINKER=$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin/$arch-linux-android28-clang"
[ $# -gt 0 ] || set -- build --release -p furl-cli
command=$1
shift
# Messages name the places in the sources they come from. Where those lie on this PC is nobody's business.
home=${CARGO_HOME:-$HOME/.cargo}
exec cargo "$command" --target "$arch-linux-android" \
    --config "target.$arch-linux-android.rustflags=['--remap-path-prefix=$home=cargo', '--remap-path-prefix=$(pwd)=furl']" "$@"
