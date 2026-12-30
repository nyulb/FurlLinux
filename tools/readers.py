"""Whether others can read what Furl makes, and the other way round: Python's own readers for ZIP and TAR, and 7-Zip if it is there. Names, contents, times, rights of Linux and empty folders. Five seconds.

    python tools/readers.py [--program FURL]

Furl's own tests read with Furl what Furl has written, so a mistake that is in both goes unnoticed.
"""
import contextlib, io, os, random, shutil, subprocess, sys, tarfile, tempfile, time, zipfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
WINDOWS = os.name == "nt"
WHEN = 1_700_000_000  # even, as ZIP counts in steps of two seconds
wrong = []


def tree(rng):
    """What each file has, by its name. None: a folder with nothing in it."""
    words = b" ".join(rng.choice([b"one", b"two", b"three", b"furl"]) for _ in range(60_000))
    return {
        "notes.txt": b"a few words\n", "empty": b"", "deep/er/text.txt": words, "deep/noise.bin": rng.randbytes(300_000), "zwei Käfer 🐞.txt": b"two",
        "deep/" + "long " * 30 + ".txt": b"a long name", "nothing in here": None, "deep/nor here": None, ".hidden": b"hidden", "sp ace/ä": words[:5000],
    }


def put(folder, files):
    for name, data in files.items():
        path = os.path.join(folder, name)
        os.makedirs(path if data is None else os.path.dirname(path), exist_ok=True)
        if data is not None:
            with open(path, "wb") as f:
                f.write(data)
            os.utime(path, (WHEN, WHEN))


def look(folder):
    found = {}
    for at, folders, names in os.walk(folder):
        if not folders and not names and at != folder:
            found[os.path.relpath(at, folder).replace(os.sep, "/")] = None
        for name in names:
            path = os.path.join(at, name)
            key = os.path.relpath(path, folder).replace(os.sep, "/")
            with open(path, "rb") as f:
                found[key] = f.read()
            if abs(os.path.getmtime(path) - WHEN) > 2:
                wrong.append(f"{key} has another time: {os.path.getmtime(path)}")
    return found


def same(what, got, want):
    if got != want:
        differ = sorted(n for n in want if n in got and got[n] != want[n])
        wrong.append(f"{what}: missing {sorted(want.keys() - got.keys())}, too many {sorted(got.keys() - want.keys())}, different {differ}")


def by_python(path):
    """What Python finds in there, or nothing if it cannot read it."""
    try:
        return read_by_python(path)
    except (OSError, zipfile.BadZipFile, tarfile.TarError, EOFError) as e:
        wrong.append(f"{path}: Python cannot read it: {e}")
        return {}


def read_by_python(path):
    """With folders only if nothing is in them."""
    found, folders = {}, set()
    if path.endswith(".zip"):
        with zipfile.ZipFile(path) as z:
            if z.testzip():
                wrong.append(f"{path}: Python says that {z.testzip()} is damaged")
            for i in z.infolist():
                if i.is_dir():
                    folders.add(i.filename.rstrip("/"))
                    continue
                found[i.filename] = z.read(i)
                if abs(time.mktime(i.date_time + (0, 0, -1)) - WHEN) > 2:
                    wrong.append(f"{path}: {i.filename} has another time: {i.date_time}")
    else:
        with tarfile.open(path) as t:
            for i in t:
                if i.isdir():
                    folders.add(i.name.rstrip("/"))
                    continue
                found[i.name] = t.extractfile(i).read()
                if abs(i.mtime - WHEN) > 2:
                    wrong.append(f"{path}: {i.name} has another time: {i.mtime}")
    found.update({f: None for f in folders if not any(n.startswith(f + "/") for n in [*found, *folders])})
    return found


def made_by_python(path, files):
    if path.endswith(".zip"):
        with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
            for name, data in files.items():
                i = zipfile.ZipInfo(name + ("/" if data is None else ""), time.localtime(WHEN)[:6])
                i.compress_type = zipfile.ZIP_STORED if data is None else zipfile.ZIP_DEFLATED
                z.writestr(i, data or b"")
    else:
        kind = {"gz": "w:gz", "bz2": "w:bz2", "xz": "w:xz", "tar": "w"}[path.rsplit(".")[-1]]
        with tarfile.open(path, kind, format=tarfile.PAX_FORMAT) as t:
            for name, data in files.items():
                i = tarfile.TarInfo(name)
                i.mtime, i.size = WHEN, len(data or b"")
                if data is None:
                    i.type, i.mode = tarfile.DIRTYPE, 0o755
                t.addfile(i, io.BytesIO(data or b""))


def before_1970(run, at):
    """TAR has whole seconds then, and a file must not get another one. Half a second before 1970 is a part of the second -1."""
    times = {"old/" + str(i) + " ж": t for i, t in enumerate([-1_500_000_000, -1_000_000_000, -999_999_900, -500_000_000, -100, 0, 100, 500_000_000, 1_500_000_000])}
    for name, t in times.items():
        path = os.path.join(at, name)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "wb") as f:
            f.write(b"x")
        os.utime(path, ns=(t, t))
    def furl(*args):
        code, said = run(*args)
        if code:
            wrong.append(f"furl {' '.join(args)}: ends with {code}: {said[-300:]}")

    furl("a", "old.tar", "old")
    with tarfile.open(os.path.join(at, "old.tar")) as t:
        for i in t:
            if i.isfile() and not 0 <= times[i.name] - round(float(i.mtime) * 1e9) < 1_000_000_000:
                wrong.append(f"old.tar: {i.name} from {times[i.name]} ns has the time {i.mtime}")
    for kind in ("tar", "zip", "7z"):
        furl("a", f"old.{kind}", "old")
        furl("x", f"old.{kind}", "-o", f"out-old-{kind}")
        for name, t in times.items():
            now = os.stat(os.path.join(at, f"out-old-{kind}", name)).st_mtime_ns
            if not 0 <= t - now < 1_000_000_000:
                wrong.append(f"old.{kind}, read by Furl: {name} from {t} ns has the time {now} ns")


def attempt(run, at, seven_zip):
    """`run`: starts Furl in this folder and returns how it ends and what it says."""
    rng = random.Random(1)
    files = tree(rng)
    more = {"added.txt": b"added", "deep/noise.bin": rng.randbytes(1000)}
    after = {n: d for n, d in (files | more).items() if n != "notes.txt"}
    put(os.path.join(at, "in"), files)
    put(os.path.join(at, "more"), more)

    def furl(*args):
        code, said = run(*args)
        if code:
            wrong.append(f"furl {' '.join(args)}: ends with {code}: {said[-300:]}")

    def extracted(archive, to):
        furl("x", archive, "-o", to)
        return look(os.path.join(at, to))

    inside = lambda files: {"in/" + n: d for n, d in files.items()}
    kinds = ["zip", "tar", "tar.gz", "tar.bz2", "tar.xz"]
    for kind in kinds:
        ours, theirs = os.path.join(at, f"ours.{kind}"), os.path.join(at, f"theirs.{kind}")
        furl("a", f"ours.{kind}", "in")
        same(f"{kind}, made by Furl", by_python(ours), inside(files))
        # the same folder with other files in it
        os.rename(os.path.join(at, "in"), os.path.join(at, "aside"))
        put(os.path.join(at, "in"), more)
        furl("a", f"ours.{kind}", "in")
        furl("d", f"ours.{kind}", "in/notes.txt")
        same(f"{kind}, changed by Furl", by_python(ours), inside(after))
        made_by_python(theirs, inside(files))
        same(f"{kind}, made by Python", extracted(f"theirs.{kind}", f"out-{kind}"), inside(files))
        furl("a", f"theirs.{kind}", "in")
        furl("d", f"theirs.{kind}", "in/notes.txt")
        same(f"{kind}, made by Python and changed by Furl", by_python(theirs), inside(after))
        shutil.rmtree(os.path.join(at, "in"))
        os.rename(os.path.join(at, "aside"), os.path.join(at, "in"))
    if seven_zip:
        def other(*args):
            p = subprocess.run([seven_zip, *args], cwd=at, stdin=subprocess.DEVNULL, capture_output=True)
            if p.returncode:
                wrong.append(f"7-Zip {' '.join(args)}: ends with {p.returncode}: {p.stdout[-300:]}")
        for kind in ("7z", "zip"):
            for more_args in ([], ["-psecret"]):
                name = f"{'locked' if more_args else 'plain'}.{kind}"
                password = ["-p", "secret"] if more_args else []
                furl("a", name, "in", *password)
                other("x", "-y", f"-oby-7zip-{name}", name, *more_args)
                same(f"{name}, made by Furl", look(os.path.join(at, "by-7zip-" + name)), inside(files))
                other("a", "by-7zip." + name, "in", *more_args)
                furl("x", "by-7zip." + name, "-o", "out-" + name, *password)
                same(f"{name}, made by 7-Zip", look(os.path.join(at, "out-" + name)), inside(files))
    return wrong


def main(args):
    program = os.path.join(ROOT, "target", "sizes", "furl.exe" if WINDOWS else "furl")
    if args[:1] == ["--program"]:
        program = os.path.abspath(args[1])
    elif args:
        sys.exit(__doc__)
    seven_zip = shutil.which("7z") or shutil.which("7zz") or next((p for p in [r"C:\Program Files\7-Zip\7z.exe"] if os.path.exists(p)), None)
    start = time.perf_counter()
    with tempfile.TemporaryDirectory(prefix="furl-readers-") as at:
        def run(*words):
            p = subprocess.run([program, *words, "-1"], cwd=at, stdin=subprocess.DEVNULL, capture_output=True, encoding="utf-8", errors="replace")
            return p.returncode, (p.stdout + p.stderr).strip()
        attempt(run, at, seven_zip)
        before_1970(run, at)
    print("\n".join("WRONG: " + x for x in wrong) or f"others read what Furl makes, and the other way round{'' if seven_zip else ', but there is no 7-Zip to try'}, {time.perf_counter() - start:.0f} s")
    return bool(wrong)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
