"""Tries the program on other disks than the tests do: pools of disks, memory sticks (FAT, exFAT), network drives. Ten seconds for each folder.

    python tools/disks.py [--program FURL] FOLDER...

Makes, changes and extracts small archives in a new folder in each of these, and deletes that in the end. Archives of all kinds get something added and taken out,
also by six programs at once; files are in the way when they are extracted; versions are kept and come out again. Everything is compared. Says only what is wrong.

The tests lie on an ordinary disk, where more things work than elsewhere: for some hours before 1.5.6 was done Furl could change no archive on a pool of disks any more,
and no test had noticed. After changes to how files are opened, locked, made or replaced, and before a release.
"""
import concurrent.futures, os, random, shutil, stat, subprocess, sys, tempfile, time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
KINDS = "furl", "zip", "7z", "tar.gz"
QUICK = [], ["-1"]  # nobody measures anything here


def save(path, data):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as f:
        f.write(data)


def contents(folder):
    """What each file in there has, by its name."""
    found = {}
    for at, _, names in os.walk(folder):
        for name in names:
            path = os.path.join(at, name)
            with open(path, "rb") as f:
                found[os.path.relpath(path, folder).replace(os.sep, "/")] = f.read()
    return found


def attempt(run, at):
    """What is wrong. `run`: starts the program in the folder `at`, and returns how it ends and what it says."""
    wrong = []
    rng = random.Random(1)

    def good(*args, code=0):
        got, said = run(*args, *QUICK[args[0] in "as"])
        if got != code:
            wrong.append(f"furl {' '.join(args)}: ends with {got} and not {code}. {said[-300:]}")

    def same(what, folder, want):
        got = contents(os.path.join(at, folder))
        if got != want:
            differ = [n for n in want if n in got and got[n] != want[n]]
            wrong.append(f"{what}: missing {sorted(want.keys() - got.keys())}, too many {sorted(got.keys() - want.keys())}, different {differ}")

    # big enough to be written in several parts, and by several threads
    save(os.path.join(at, "in", "big.bin"), rng.randbytes(9 << 20) + b"".join(b"line %d of many\n" % rng.randrange(9999) for _ in range(900_000)))
    save(os.path.join(at, "in", "a.txt"), b"a")
    save(os.path.join(at, "in", "deep", "zwei Käfer.txt"), b"two")
    save(os.path.join(at, "in", "empty"), b"")
    for i in range(8):
        save(os.path.join(at, f"{i}.txt"), b"this is %d\n" % i)
    first = {"in/" + name: data for name, data in contents(os.path.join(at, "in")).items()}
    alone = {f"{i}.txt": b"this is %d\n" % i for i in range(8)}

    for kind in KINDS:
        archive, out = f"x.{kind}", f"out-{kind}"
        good("a", archive, "in")
        good("x", archive, "-o", out)
        same(f"{archive}, extracted", out, first)
        good("a", archive, "0.txt")
        good("a", archive, "1.txt")
        good("d", archive, "0.txt")
        with concurrent.futures.ThreadPoolExecutor(6) as pool:
            done = list(pool.map(lambda i: (i, *run("a", archive, f"{i}.txt", "-1")), range(2, 8)))
        added = [f"{i}.txt" for i, code, _ in done if code == 0]
        if not added:
            wrong.append(f"{archive}: of six programs that add something at once none gets it done. {done[0][2][-300:]}")
        want = first | {name: alone[name] for name in ["1.txt", *added]}
        good("t", archive)
        good("x", archive, "-o", out + "-2")
        same(f"{archive}, after changes by several programs", out + "-2", want)
        # something is there already, and nobody can be asked
        mine = os.path.join(at, out, "in", "a.txt")
        for more, code, stays in ([], 1, True), (["-s"], 0, True), (["-y"], 0, False):
            save(mine, b"mine")
            if not stays:
                os.chmod(mine, stat.S_IREAD)
            good("x", archive, "-o", out, *more, code=code)
            same(f"{archive}, extracted over files {' '.join(more)}", out, want | ({"in/a.txt": b"mine"} if stays else {}))

    versions = []
    for i in range(3):
        save(os.path.join(at, "in", "a.txt"), b"version %d" % i)
        if i == 2:
            os.remove(os.path.join(at, "in", "empty"))
        good("s", "versions.furl", "in")
        versions.append({"in/" + name: data for name, data in contents(os.path.join(at, "in")).items()})
    for i, want in enumerate(versions):
        good("x", "versions.furl", "-v", str(i + 1), "-o", f"version-{i + 1}")
        same(f"version {i + 1}", f"version-{i + 1}", want)
    good("f", "versions.furl", "1")
    good("t", "versions.furl")
    # the archive lies in the folder that it packs, and never in itself
    now = versions[-1]
    for i, (word, name) in enumerate((("s", "self.furl"), ("a", "self.zip"))):
        for again in 1, 2:
            good(word, f"in/{name}", "in")
            good("x", f"in/{name}", "-o", f"self-{i}{again}")
            same(f"{name} in the folder that it packs, {again}", f"self-{i}{again}", now)
        if os.path.exists(os.path.join(at, "in", name)):
            os.remove(os.path.join(at, "in", name))
    # an ordinary archive becomes one with versions, for which it is made anew
    good("x", "x.furl", "-o", "before")
    good("s", "x.furl", "in")
    good("x", "x.furl", "-v", "1", "-o", "after")
    same("version 1 of what was an ordinary archive", "after", contents(os.path.join(at, "before")))

    ours = {f"self-{i}{again}" for i in (0, 1) for again in (1, 2)}
    ours |= {"in", "versions.furl", "version-1", "version-2", "version-3", "before", "after", *alone}
    left = set(os.listdir(at)) - ours - {name for k in KINDS for name in (f"x.{k}", f"out-{k}", f"out-{k}-2")}
    if left:
        wrong.append(f"left behind: {sorted(left)}")
    return wrong


def main(args):
    program = os.path.join(ROOT, "target", "sizes", "furl.exe" if os.name == "nt" else "furl")
    if args[:1] == ["--program"]:
        program, args = os.path.abspath(args[1]), args[2:]
    elif args:
        subprocess.run(["cargo", "build", "-q", "--profile", "sizes", "-p", "furl-cli"], cwd=ROOT, check=True)
    if not args:
        sys.exit(__doc__)
    bad = False
    for folder in args:
        at, start = tempfile.mkdtemp(prefix="furl-disks-", dir=folder), time.perf_counter()

        def run(*words):
            p = subprocess.run([program, *words], cwd=at, stdin=subprocess.DEVNULL, capture_output=True, encoding="utf-8", errors="replace")
            return p.returncode, (p.stdout + p.stderr).strip()

        def writable(again, path, _):
            os.chmod(path, stat.S_IWRITE)
            again(path)

        try:
            wrong = attempt(run, at)
        finally:
            shutil.rmtree(at, onerror=writable)
        print(f"{folder}: {'WRONG' if wrong else 'good'}, {time.perf_counter() - start:.0f} s", *wrong, sep="\n  ")
        bad |= bool(wrong)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
