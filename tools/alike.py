"""Whether two files or two folders have the same contents, read byte by byte. For everything that says so about what has been unpacked.

filecmp of Python's library is not fit for that. It remembers what it has compared by name, size and time, also with shallow=False, and whoever unpacks restores all three:
when several programs unpack to the same place in turns, it only looks at what the first one has made. And it passes over folders called .git or __pycache__.

    python tools/alike.py A B      two files or two folders; ends with 1 if they differ
    python tools/alike.py          tries itself out
"""
import concurrent.futures, os, sys, tempfile

PART = 1 << 20


def same_file(a, b):
    with open(a, "rb") as x, open(b, "rb") as y:
        while True:
            p, q = x.read(PART), y.read(PART)
            if p != q:
                return False
            if not p:
                return True


def pairs(a, b):
    """All files of two folders that have to be the same, or None if there is something in only one of them."""
    here, there = ({x.name: x.is_dir() for x in os.scandir(folder)} for folder in (a, b))
    if here != there:
        return None
    found = []
    for name, is_folder in here.items():
        one = os.path.join(a, name), os.path.join(b, name)
        more = pairs(*one) if is_folder else [one]
        if more is None:
            return None
        found += more
    return found


def same(a, b):
    if os.path.isfile(a):
        return os.path.isfile(b) and same_file(a, b)
    files = pairs(a, b) if os.path.isdir(b) else None
    if files is None:
        return False
    with concurrent.futures.ThreadPoolExecutor(8) as pool:
        return all(pool.map(lambda x: same_file(*x), files, chunksize=16))


def try_out(same):
    with tempfile.TemporaryDirectory(prefix="furl-alike-") as work:
        def put(name, data):
            path = os.path.join(work, name)
            os.makedirs(os.path.dirname(path), exist_ok=True)
            with open(path, "wb") as f:
                f.write(data)
            os.utime(path, (1_700_000_000, 1_700_000_000))

        a, b = (os.path.join(work, x) for x in ("a", "b"))
        for side in ("a", "b"):
            put(side + "/one.bin", b"1" * (PART + 5))
            put(side + "/.git/two", b"2")
            put(side + "/deep/er/three", b"")
        one = lambda x: os.path.join(x, "one.bin")
        yield "the same", same(a, b) and same(one(a), one(b))
        # another program has unpacked something else to the same place, with the same size and time
        put("b/one.bin", b"1" * PART + b"1121 "[:5])
        yield "a file with one other byte", not same(one(a), one(b))
        yield "a folder with such a file", not same(a, b)
        put("b/one.bin", b"1" * (PART + 5))
        put("b/.git/two", b"3")
        yield "a file in .git", not same(a, b)
        put("b/.git/two", b"2")
        put("b/__pycache__/four", b"")
        yield "a folder too many", not same(a, b) and not same(b, a)
        yield "nothing there", not same(a, os.path.join(work, "c")) and not same(one(a), os.path.join(work, "c"))


if __name__ == "__main__":
    if len(sys.argv) == 3 and all(map(os.path.exists, sys.argv[1:])):
        good = same(*sys.argv[1:])
        print("the same" if good else "NOT the same")
        sys.exit(not good)
    if len(sys.argv) != 1:
        sys.exit(__doc__)
    wrong = [what for what, good in try_out(same) if not good]
    print("not noticed: " + ", ".join(wrong) if wrong else "good")
    sys.exit(bool(wrong))
