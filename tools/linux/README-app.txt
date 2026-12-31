Furl {version} for Linux, with its app: rolls files up tight

    ./install-linux.sh                 puts Furl among your programs, for you alone and without administrator rights
    ./install-linux.sh --menus         also opens .furl files with Furl and adds it to the right-click menu of KDE's file manager
    ./install-linux.sh --uninstall     takes all of that away again; your settings stay

The app is then called Furl, or furl-app in a terminal, and "furl" is the command line tool. You can also start ./FurlApp right here without
installing anything. For a new version, unpack its package and run ./install-linux.sh again.

It needs {processor}, a desktop with Wayland, glibc 2.30 or newer and
libxkbcommon, which nearly every desktop has. It looks best with the font Noto Sans.

.furl works without anything else, and .zip can be opened. To make .zip, and for .tar.gz, .7z, .rar, .iso and others, Furl uses libraries if they are
installed:
    libarchive.so.13    Debian, Ubuntu: libarchive13 or libarchive13t64; Fedora: libarchive; Arch: libarchive
    7z.so               version 23 or newer of the package 7zip; opens a few more kinds, and makes .7z archives readable with a password

This is an unofficial port: https://github.com/nyulb/FurlLinux
Furl itself is by rockenrooster: https://github.com/rockenrooster/Furl
Both are free software under the MIT License. What they contain of others is in THIRD-PARTY-NOTICES.md and LICENSES-APP.txt.
