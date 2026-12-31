#!/usr/bin/env bash
# Installs Furl's app and command line tool for the user, without administrator rights. From the package with the finished programs it takes
# those, from the sources it builds them first.
#
#   ./install-linux.sh               installs, or brings an older one up to date. To build takes minutes, because all code is optimised as one
#   ./install-linux.sh --build-only  only builds: target/release/FurlApp and furl
#   ./install-linux.sh --menus       also opens .furl files with Furl and puts it into the right-click menu of KDE's file manager. Both
#                                    can be switched on and off in the settings of the app as well
#   ./install-linux.sh --uninstall   takes all of that away; settings stay in ~/.local/share/furl
#
# To build it needs Rust (https://rustup.rs), gcc and libxkbcommon. The app needs libxkbcommon and a desktop with Wayland, and looks best with the font Noto Sans.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"
programs=${XDG_DATA_HOME:-$HOME/.local/share}/../lib/furl
commands=$HOME/.local/bin
wish=()
build_only=0
for argument in "$@"; do
    case $argument in
        --menus) wish=(open,menu,others) ;;
        --build-only) build_only=1 ;;
        --uninstall)
            if [[ -x $programs/FurlApp ]]; then "$programs/FurlApp" --uninstall; fi
            for name in FurlApp furl; do
                link=$commands/${name/FurlApp/furl-app}
                if [[ $(readlink "$link" || true) == */lib/furl/$name ]]; then rm "$link"; fi
                rm -f "$programs/$name"
            done
            if [[ -d $programs ]]; then rmdir --ignore-fail-on-non-empty "$programs"; fi
            echo "Furl is gone."
            exit ;;
        *) sed -n '2,/^set/{/^#/s/^# \{0,1\}//p}' "$0"; exit 2 ;;
    esac
done

from=target/release
if [[ -f FurlApp && -f furl && ! -e Cargo.toml ]]; then
    from=.
else
    # Not together: cargo joins the features of all it builds at a time.
    cargo build --release -p furl-app
    cargo build --release -p furl-cli
fi
if ((build_only)); then exit; fi

mkdir -p "$programs" "$commands"
programs=$(readlink -f "$programs")
for name in FurlApp furl; do
    # a copy that is running keeps its file
    install -m 755 "$from/$name" "$programs/$name.new"
    mv -f "$programs/$name.new" "$programs/$name"
    link=$commands/${name/FurlApp/furl-app}
    if [[ -e $link && ! -L $link ]]; then
        echo "$link is something else and stays as it is."
    else
        ln -sfn "$programs/$name" "$link"
    fi
done
"$programs/FurlApp" --install "${wish[@]}"
echo "Furl is among your programs now; in a terminal it is furl-app, and the command line tool is furl."
