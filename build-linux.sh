#!/usr/bin/env bash
# Builds furl for Linux and puts what people get into dist/: furl-<version>-linux-x64.tar.gz, with its checksum beside it. Nothing is
# published. Runs on any Linux and in the Git Bash of Windows. All it needs is Rust (https://rustup.rs): no C compiler, no Linux on Windows.
#
#   ./build-linux.sh                  the package for x86-64
#   ./build-linux.sh --arm64          that for ARM64, furl-<version>-linux-arm64.tar.gz
#   ./build-linux.sh --app            furl-app-<version>-linux-x64.tar.gz: the app, the command line tool and what installs both. Needs glibc 2.30
#                                     And Furl-<version>-x86_64.AppImage, if target/appimage has what makes it; see the end of this file
#   ... --program-only                only the program, target/x86_64-unknown-linux-gnu/release/furl or target/aarch64-unknown-linux-gnu/release/furl
#
# In the end the program packs and unpacks itself, on Windows with WSL if that is installed: LINUX=name says which of the systems there does it, or none.
# One for another processor than this PC has nobody can try here.
#
# The program works on every Linux with glibc 2.17 or newer (all large distributions since 2014), whatever the one has that it is built on: it is linked
# against stand-ins of the system's libraries, made from tools/linux/glibc-2.17.txt.
set -euo pipefail
export MSYS_NO_PATHCONV=1 MSYS2_ARG_CONV_EXCL='*' # or Git Bash would turn paths of Linux into some of Windows
cd "$(dirname "$0")"
processor=x86_64 people=x64 only= app= loader=ld-linux-x86-64.so.2 folder=/lib64
for option in "$@"; do
    case $option in
        --arm64) processor=aarch64 people=arm64 loader=ld-linux-aarch64.so.1 folder=/lib ;;
        --program-only) only=yes ;;
        --app) app=yes ;;
        *) echo "build-linux.sh: unknown option $option" >&2; exit 2 ;;
    esac
done
target=$processor-unknown-linux-gnu
[ -z "$app" ] || [ "$processor$only" = x86_64 ] || { echo "build-linux.sh: --app goes with no other option" >&2; exit 2; }
fail() { echo "build-linux.sh: $*" >&2; exit 1; }
# as programs of Windows want them
native() { if command -v cygpath >/dev/null; then cygpath -m "$1"; else echo "$1"; fi; }

version=$(sed -n 's/^version = "\([0-9]*\.[0-9]*\.[0-9]*\)".*/\1/p' Cargo.toml | head -1)
[ -n "$version" ] || fail "no version in Cargo.toml"
command -v cargo >/dev/null || fail "there is no cargo; https://rustup.rs has it"
channel=$(sed -n 's/^channel = "\(.*\)"/\1/p' rust-toolchain.toml)
sysroot=$(rustc --print sysroot | tr -d '\r')
[ -d "$sysroot/lib/rustlib/$target/lib" ] || rustup target add --toolchain "$channel" "$target"
host=$(rustc -vV | tr -d '\r' | sed -n 's/^host: //p')
linker=$sysroot/lib/rustlib/$host/bin/rust-lld
[ -e "$linker" ] || linker=$linker.exe
[ -e "$linker" ] || fail "this toolchain has no rust-lld"

# ---- the stand-ins: libraries with the right names and versions, and nothing in them
root=$(native "$PWD")
stubs=target/linux-libraries
rm -rf "$stubs" && mkdir -p "$stubs"
compile() { rustc --crate-name part --target "$target" --emit=obj -C panic=abort -o "$2" "$1"; }
# Linux for ARM64 is younger than most of these versions: glibc has had it since 2.17, and all that was there then has that version.
awk -v folder="$stubs" -v processor="$processor" -v loader="$loader" '
    /^#/ || /^$/ { next }
    processor == "aarch64" && /^GLIBC_[0-9.]+:/ { if (library in seen) sub(/^GLIBC_[0-9.]+:/, ""); else { sub(/^GLIBC_[0-9.]+:/, "GLIBC_2.17:"); seen[library] = 1 } }
    /^\[ld-linux/ { $0 = "[" loader "]" }
    /^\[/ { library = substr($0, 2, length($0) - 2); print library; next }
    / *[A-Z]+_[0-9.]+:/ { version = $1; sub(":", "", version); $1 = ""; if (!(library in last)) last[library] = "" ; open_version() }
    { for (i = 1; i <= NF; i++) if ($i != "") add($i) }
    function open_version() {
        if (last[library] != "") printf "} %s;\n", before[library] > (folder "/" library ".map")
        before[library] = last[library]
        last[library] = version
        printf "%s { global:\n", version > (folder "/" library ".map")
    }
    function add(name,   kind) {
        kind = sub(/\*$/, "", name) ? "object" : "function"
        printf "%s;\n", name > (folder "/" library ".map")
        printf ".globl \"%s\"\n.type \"%s\",@%s\n\"%s\": .quad 0\n.size \"%s\",8\n", name, name, kind, name, name > (folder "/" library ".s")
    }
    END { for (library in last) printf "} %s;\n", before[library] > (folder "/" library ".map") }
' tools/linux/glibc-2.17.txt ${app:+tools/linux/app.txt} > "$stubs/list"
while read -r library; do
    { echo '#![no_std] #![crate_type = "lib"] core::arch::global_asm!(r#".text'; cat "$stubs/$library.s"; echo '"#);'; } > "$stubs/$library.rs"
    compile "$stubs/$library.rs" "$stubs/$library.o"
    # -lc looks for libc.so, and what the program asks for in the end is libc.so.6
    name=${library%%.so*}
    [ "$library" != "$loader" ] || name=libloader
    "$linker" -flavor gnu -shared -soname "$library" --version-script="$stubs/$library.map" -o "$stubs/$name.so" "$stubs/$library.o"
done < "$stubs/list"
compile tools/linux/start.rs "$stubs/start.o"

# ---- the program
# Messages about mistakes name the source file that they come from. Where that lies on this PC, with the name of its user, is nobody's business.
separator=$'\x1f'
if [ $processor = aarch64 ]; then needs=(-C target-feature=+crc); else needs=(-C target-cpu=x86-64-v3); fi
flags=("${needs[@]}" -C linker=rust-lld -C linker-flavor=ld.lld
    -C "link-arg=-L$root/$stubs" -C "link-arg=$root/$stubs/start.o" -C link-arg=-lloader
    -C "link-arg=--dynamic-linker=$folder/$loader" -C link-arg=-znoexecstack
    "--remap-path-prefix=$(native "$HOME")=~" "--remap-path-prefix=$root=.")
[ "$root" = "$PWD" ] || flags+=("--remap-path-prefix=$(cygpath -w "$HOME")=~" "--remap-path-prefix=$(cygpath -w "$PWD")=.")
encoded=$(printf "%s$separator" "${flags[@]}")
export CARGO_ENCODED_RUSTFLAGS=${encoded%"$separator"}
program=target/$target/release/furl
programs=("$program")
cargo build --release --locked --target "$target" -p furl-cli
# not together: cargo joins the features of all it builds at a time
if [ -n "$app" ]; then
    # Else pkg-config names the folder of this PC's own libraries, and the linker looks there before it looks at the stand-ins.
    printf 'Name: xkbcommon\nDescription: stand-in\nVersion: 0.5.0\nLibs: -L%s -lxkbcommon\n' "$root/$stubs" > "$stubs/xkbcommon.pc"
    PKG_CONFIG_LIBDIR=$root/$stubs PKG_CONFIG_PATH='' cargo build --release --locked --target "$target" -p furl-app
    programs+=("target/$target/release/FurlApp")
    newest=$(grep -aoE 'GLIBC_2\.[0-9]+' "${programs[1]}" | sort -Vu | tail -1)
    [ "$(printf '%s\n' "$newest" GLIBC_2.30 | sort -V | tail -1)" = GLIBC_2.30 ] || fail "FurlApp needs $newest"
fi
name=$(basename "$HOME")
for one in "${programs[@]}"; do
    if grep -aqF "$(native "$HOME")" "$one" || grep -aqF "$root" "$one" || grep -aqF "/$name/" "$one"; then
        fail "$one contains paths of this PC"
    fi
done

# ---- whether it works
try=target/linux-try
rm -rf "$try" && mkdir -p "$try" && cp "$program" LICENSE "$try"
steps='./furl a try.furl furl LICENSE -q && ./furl t try.furl -q && ./furl x try.furl -o out -q && cmp furl out/furl && cmp LICENSE out/LICENSE'
if [ "$(uname -m)" != $processor ]; then
    echo "build-linux.sh: this PC has another processor, so nobody has tried the program" >&2
elif [ "$(uname -s)" = Linux ]; then
    (cd "$try" && sh -c "$steps") || fail "the program does not work"
elif [ "${LINUX:-}" != none ] && wsl.exe ${LINUX:+-d "$LINUX"} -e true >/dev/null 2>&1; then
    wsl.exe ${LINUX:+-d "$LINUX"} --cd "$root/$try" -e sh -c "$steps" || fail "the program does not work"
else
    echo "build-linux.sh: there is no Linux here, so nobody has tried the program" >&2
fi
rm -rf "$try"
[ -z "$only" ] || { ls -l "$program"; exit 0; }

# ---- what people get
name=furl${app:+-app}-$version-linux-$people
rm -rf "dist/$name" "dist/$name.tar.gz" "dist/$name.tar.gz.sha256" && mkdir -p "dist/$name"
cp "$program" "dist/$name/furl"
cp LICENSE "dist/$name/LICENSE"
cp THIRD-PARTY-NOTICES.md "dist/$name/THIRD-PARTY-NOTICES.md"
[ $processor = x86_64 ] && needs="a processor with AVX2 (Intel since 2013, AMD since 2015)" || needs="an ARM64 processor (nearly all of them; ARMv8.0 only with CRC32)"
readme=README.txt files=("$name/LICENSE" "$name/README" "$name/THIRD-PARTY-NOTICES.md")
if [ -n "$app" ]; then
    readme=README-app.txt
    cp "target/$target/release/FurlApp" install-linux.sh "dist/$name/"
    python3 tools/linux/licences.py > "dist/$name/LICENSES-APP.txt"
    files+=("$name/LICENSES-APP.txt")
    runs=("$name/FurlApp" "$name/install-linux.sh")
fi
sed "s/{version}/$version/g; s/{processor}/$needs/" "tools/linux/$readme" > "dist/$name/README"
sed -i 's/\r$//' "dist/$name/"{LICENSE,THIRD-PARTY-NOTICES.md,README}
# The same files give the same archive: no names of users, no times but that of the commit. Windows does not know which files are programs.
when=${SOURCE_DATE_EPOCH:-$(git log -1 --format=%ct 2>/dev/null || date +%s)}
pack=(tar --format=ustar --owner=0 --group=0 --numeric-owner --mtime="@$when" -C dist)
"${pack[@]}" --mode=755 -cf "dist/$name.tar" --no-recursion "$name" "$name/furl" ${runs[@]+"${runs[@]}"}
"${pack[@]}" --mode=644 -rf "dist/$name.tar" "${files[@]}"
gzip -9n "dist/$name.tar"
(cd dist && sha256sum "$name.tar.gz" | sed 's/\*/ /' > "$name.tar.gz.sha256")
ls -l "dist/$name.tar.gz" "dist/$name/furl"
cat "dist/$name.tar.gz.sha256"

# ---- the same as an AppImage: one file that needs no installing
# The tools of the AppImage project are not downloaded here. From https://github.com/AppImage, into target/appimage:
#   appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage
#   type2-runtime/releases/download/20251108/runtime-x86_64
[ -n "$app" ] || exit 0
tools=target/appimage
if [ ! -e "$tools/appimagetool-x86_64.AppImage" ] || [ ! -e "$tools/runtime-x86_64" ]; then
    echo "build-linux.sh: no AppImage, because $tools lacks the tools; the end of this script names them" >&2
    exit 0
fi
sha256sum --check --quiet - <<EOF || fail "these are not the tools for AppImages that this script knows"
ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0  $tools/appimagetool-x86_64.AppImage
2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d  $tools/runtime-x86_64
EOF
chmod 755 "$tools/appimagetool-x86_64.AppImage"
inside=$tools/Furl.AppDir
rm -rf "$inside" "$tools/share" && mkdir -p "$inside/usr/bin" "$inside/usr/share/doc/furl"
cp "dist/$name/"{FurlApp,furl} "$inside/usr/bin/"
cp "dist/$name/"{LICENSE,THIRD-PARTY-NOTICES.md,LICENSES-APP.txt} tools/linux/APPIMAGE-RUNTIME.txt "$inside/usr/share/doc/furl/"
install -m 755 tools/linux/AppRun "$inside/AppRun"
# The app writes its own entry for the menu and draws its own icons.
XDG_DATA_HOME=$PWD/$tools/share "$inside/usr/bin/FurlApp" --install >/dev/null
cp -r "$tools/share/icons" "$inside/usr/share/"
cp "$tools/share/icons/hicolor/256x256/apps/furl.png" "$inside/furl.png"
sed 's|^Exec=.*|Exec=FurlApp %f|; s|^MimeType=.*|MimeType=application/x-furl;|; /^X-Furl-/d' "$tools/share/applications/furl.desktop" > "$inside/furl.desktop"
image=dist/Furl-$version-x86_64.AppImage
SOURCE_DATE_EPOCH=$when ARCH=x86_64 VERSION=$version APPIMAGE_EXTRACT_AND_RUN=1 "$tools/appimagetool-x86_64.AppImage" --no-appstream \
    --runtime-file "$tools/runtime-x86_64" "$inside" "$image"
chmod 755 "$image"
(cd dist && sha256sum "${image#dist/}" > "${image#dist/}.sha256")
[ "$(APPIMAGE_EXTRACT_AND_RUN=1 "$image" --version)" = "Furl $version" ] || fail "the AppImage does not work"
ls -l "$image"
cat "$image.sha256"
