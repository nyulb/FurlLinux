"""Whether the tools for tests and benchmarks notice what is wrong: each gets a mistake of a kind that it once took for success. Two seconds; part of tools/check.py.

    python tools/selftest.py
"""
import contextlib, importlib.util, io, json, os, stat, sys, tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
wrong = []


def load(path):
    sys.path.insert(0, os.path.join(ROOT, os.path.dirname(path)))
    spec = importlib.util.spec_from_file_location(os.path.basename(path)[:-3], os.path.join(ROOT, path))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def ends(run, *args):
    """How it ends: with what it returns, or with the words it gives up with."""
    with contextlib.redirect_stdout(io.StringIO()):
        try:
            return run(*args)
        except SystemExit as e:
            return str(e.code)


def check(what, good):
    if not good:
        wrong.append(what)


def suite(work):
    """A program that crashes when it is to list its tests has none that fail, and one that skips half of them neither."""
    tool = load("tools/suite.py")
    tool.TIMES = os.path.join(work, "suite.json")

    def program(name, listed, code=0, said="2 passed; 0 failed; 0 ignored"):
        script = f"import sys\nif '--list' in sys.argv: print({listed!r}); sys.exit({code})\nprint('test result: ok. {said}')\n"
        with open(os.path.join(work, name + ".py"), "w") as f:
            f.write(script)
        path = os.path.join(work, name + (".cmd" if os.name == "nt" else ""))
        with open(path, "w") as f:
            f.write(f'@"{sys.executable}" "{path[:-4]}.py" %*\n' if os.name == "nt" else f'#!/bin/sh\nexec "{sys.executable}" "{path}.py" "$@"\n')
        os.chmod(path, os.stat(path).st_mode | stat.S_IXUSR)
        return path, work

    both = "a: test\nb: test\n\n2 tests, 0 benchmarks"
    good = program("good", both)
    for what, programs, only, right in [
        ("good", {"unit": good}, [], 0),
        ("some are ignored", {"x": program("ignored", both, said="1 passed; 0 failed; 1 ignored")}, [], 0),
        ("a program without tests", {"unit": good, "x": program("none", "0 tests, 0 benchmarks", said="0 passed; 0 failed; 0 ignored")}, [], 0),
        ("one fails", {"x": program("fails", both, said="1 passed; 0 failed; 0 ignored")}, [], 1),
        ("a program, and a test of it", {"unit": good}, ["unit", "a"], 0),
        ("a crash when it lists them", {"unit": good, "x": program("crash", "", 101)}, [], "does not say which tests it has"),
        ("the list ends too early", {"x": program("short", "a: test\n\n2 tests, 0 benchmarks")}, [], "does not say which tests it has"),
        ("a name that no test has", {"unit": good}, ["a", "nobody"], "no test is called like this: nobody"),
        ("nothing at all", {}, [], "there are no tests"),
    ]:
        r = ends(tool.run_all, programs, only, [])
        check(f"suite.py, {what}: {r}", r == right if isinstance(right, int) else right in str(r))


def corpora(work):
    """Whoever packs a set that is not there must not lose the master copy, which may be all that is left of it."""
    tool = load("tools/corpora.py")
    tool.data.DATA, tool.MASTERS = os.path.join(work, "data"), os.path.join(work, "masters")
    here = os.path.join(tool.data.DATA, "set")
    os.makedirs(os.path.join(here, "deep"))
    for name in ("one", "deep/two"):
        with open(os.path.join(here, name), "w") as f:
            f.write(name)
    known = tool.pack("set")
    check("corpora.py, a master copy", known["files"] == 2 and tool.digest(tool.master_of("set")) == known["master"])
    copy = tool.copy

    def bad_disk(source, target):
        h = copy(source, target)
        with open(target, "r+b") as f:
            f.write(b"?")
        return h

    def refuses(what):
        r = ends(tool.pack, "set")
        check(f"corpora.py, {what}: {r}", isinstance(r, str) and tool.digest(tool.master_of("set")) == known["master"])

    tool.copy = bad_disk
    refuses("a disk that writes something else")
    tool.copy = copy
    os.rename(here, here + " is away")
    refuses("the files are gone")
    os.mkdir(here)
    refuses("the folder is empty")
    os.rmdir(here)
    tool.restore("set", known)
    check("corpora.py, what comes back", all(known[k] == v for k, v in tool.describe("set").items()))


def disks(work):
    """A program that says that all is well, and does nothing."""
    tool = load("tools/disks.py")
    wrong = tool.attempt(lambda *words: (0, ""), work)
    check(f"disks.py: {wrong}", any("versions" in x or "version" in x for x in wrong) and all(any(x.startswith(f"x.{k}, extracted") for x in wrong) for k in tool.KINDS))


def compare(work):
    """Numbers that are stored and used again without being measured stay what they are."""
    tool = load("bench/compare.py")
    tool.scanner = lambda: "off"
    options = type("Options", (), {"furl": sys.executable, "tools": None})
    path = os.path.join(work, "others.json")
    tool.write_down(path, "x", 100, 1, {"7-Zip": dict(pack=[1.0, 3.0, 5.0], unpack=[0.5, 0.7, 0.6], size=10, memory=5e6, memory_x=6e6)}, options)
    with open(path) as f:
        first = f.read()
    for _ in range(3):
        tool.write_down(path, "x", 100, 1, tool.stored(path, "x", 100, 1), options)
    with open(path) as f:
        check("compare.py, stored numbers", f.read() == first and json.loads(first)["inputs"]["x"]["tools"]["7-Zip"]["pack"] == [1.0, 3.0])


def main():
    for tool in [suite, corpora, disks, *([compare] if os.name == "nt" else [])]:  # benchmarks run on Windows only
        with tempfile.TemporaryDirectory(prefix="furl-selftest-") as work:
            tool(work)
    print("\n".join("WRONG: " + x for x in wrong) or "all of them notice what is wrong")
    sys.exit(bool(wrong))


if __name__ == "__main__":
    main()
