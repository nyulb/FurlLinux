#!/bin/bash
# Builds Furl's app on Linux and runs it in Wine, with a prefix of its own.
#
#   ./run-linux.sh [--build] [files or arguments of the app...]
#
#   ./run-linux.sh                              the start page
#   ./run-linux.sh photos.furl                  opens an archive
#   ./run-linux.sh --create Pictures notes.txt  asks what to make of them
#   ./run-linux.sh --extract photos.zip         asks where to
#
# Needs rustup, MinGW-w64 (gcc), Wine 11 and Noto Sans. FURL_PREFIX says where Wine keeps its files.
set -euo pipefail

root=$(dirname "$(readlink -f "$0")")
target=x86_64-pc-windows-gnu
built=$root/target/$target/release
export WINEPREFIX=${FURL_PREFIX:-${XDG_DATA_HOME:-$HOME/.local/share}/furl/wine}
export WINEDEBUG=${WINEDEBUG:--all}
# No questions about Mono and Gecko, and above all no winemenubuilder: it would change which programs the desktop opens files with.
export WINEDLLOVERRIDES="mscoree,mshtml,winemenubuilder.exe=${WINEDLLOVERRIDES:+;$WINEDLLOVERRIDES}"

if [[ ${1-} == --build || ! -f $built/FurlApp.exe ]]; then
    [[ ${1-} == --build ]] && shift
    (cd "$root" && rustup target add $target && cargo build --locked --release --target $target -p furl-app -p furl-cli)
fi
# opens RAR, 7z and others, and is looked for beside the program
cp -u "$root/third_party/7-Zip/7z.dll" "$built/"

# "dark" where the desktop is
light=1
if [[ $(gsettings get org.gnome.desktop.interface color-scheme 2>/dev/null) == *dark* ]]; then light=0; fi

mkdir -p "$WINEPREFIX"
if [[ ! -f $WINEPREFIX/system.reg ]]; then
    echo "Setting up Wine in $WINEPREFIX ..."
    wineboot -i
fi
cp -u "$root/linux/furl-icons.ttf" "$WINEPREFIX/drive_c/windows/Fonts/"
settings=$(mktemp --suffix=.reg)
trap 'rm -f "$settings"' EXIT
cat > "$settings" <<REG
REGEDIT4

[HKEY_CURRENT_USER\\Software\\Wine\\Fonts\\Replacements]
"Segoe UI"="Noto Sans"
"Segoe UI Light"="Noto Sans"
"Segoe Fluent Icons"="Furl Icons"

[HKEY_LOCAL_MACHINE\\Software\\Microsoft\\Windows NT\\CurrentVersion\\Fonts]
"Furl Icons (TrueType)"="furl-icons.ttf"

[HKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize]
"AppsUseLightTheme"=dword:0000000$light
REG
wine regedit /S "$(winepath -w "$settings")"

# Names of files are to be those of Windows.
arguments=()
for a in "$@"; do
    if [[ $a != --* && -e $a ]]; then a=$(winepath -w "$(realpath "$a")"); fi
    arguments+=("$a")
done
wine "$built/FurlApp.exe" "${arguments[@]}"
