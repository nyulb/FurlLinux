"""Judges a change by whole archives: size, time and peak memory in both directions, for every set by itself, with two or more builds that take turns.

    python bench/trial.py OLD.exe NEW.exe [...] [--sets NAME,...] [--levels 2,3] [-n RUNS] [--threads N,...] [--work FOLDER] [--data FOLDER] [--json FILE]

A build may be followed by settings, as in "new.exe NAME=VALUE". Everything is unpacked to files and compared with the original, once for each build. Inputs are copied to
--data first if that is given (a RAM disk), and taken from there. The table has old / new pairs; times are the middle of all runs,
with the best ones behind them. Memory: the most that was in use at a time (working set, with the parts of files that are mapped), and the most that was asked for
(private bytes); the largest of all runs.

Runs behind tools/benchlock.py by itself: never wrap it.
"""
import argparse, ctypes, hashlib, json, os, shutil, statistics, subprocess, sys, tempfile, time
from ctypes import wintypes

sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "tools"))
import benchlock, sets as data
from alike import same


class Counters(ctypes.Structure):
    _fields_ = [("cb", wintypes.DWORD), ("faults", wintypes.DWORD)] + [
        (n, ctypes.c_size_t) for n in ("peak_ws", "ws", "a", "b", "c", "d", "pagefile", "peak_pagefile")]


kernel, psapi = ctypes.WinDLL("kernel32"), ctypes.WinDLL("psapi")
kernel.GetProcessTimes.argtypes = [ctypes.c_void_p] + [ctypes.c_void_p] * 4
psapi.GetProcessMemoryInfo.argtypes = [ctypes.c_void_p, ctypes.c_void_p, wintypes.DWORD]


def run(command, settings):
    """Wall time, processor time, and peak memory in both ways to count it."""
    start = time.perf_counter()
    p = subprocess.Popen(command, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE,
                         env=dict(os.environ, **settings), creationflags=subprocess.ABOVE_NORMAL_PRIORITY_CLASS)
    error = p.stderr.read()
    code = p.wait()
    wall = time.perf_counter() - start
    if code:
        sys.exit(f"{command} failed with {code}: {error.decode('utf-8', 'replace')[-500:]}")
    t = [ctypes.c_ulonglong() for _ in range(4)]
    kernel.GetProcessTimes(int(p._handle), *[ctypes.byref(x) for x in t])
    m = Counters(cb=ctypes.sizeof(Counters))
    psapi.GetProcessMemoryInfo(int(p._handle), ctypes.byref(m), m.cb)
    return wall, (t[2].value + t[3].value) / 1e7, m.peak_ws, m.peak_pagefile


def digest(path):
    with open(path, "rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def bring(name, sets, to):
    """The set in a folder of its own, copied once."""
    source = data.path_of(name, sets)
    if not to:
        return source
    here = os.path.join(to, sets[name]["path"].replace("/", os.sep))
    if not os.path.exists(here):
        os.makedirs(os.path.dirname(here), exist_ok=True)
        shutil.copytree(source, here) if os.path.isdir(source) else shutil.copy2(source, here)
    return here


def measure(o):
    """Returns 1 if something did not come out as it went in."""
    sets = data.load()
    results = []
    for name in data.chosen(o.sets, sets, lambda s: s.get("goal")):
        source = bring(name, sets, o.data)
        for level in o.levels.split(","):
            for threads in (o.threads or "0").split(","):
                results.append(one_set(o, name, source, level, int(threads)))
                show(results[-1])
                if o.json:
                    known = json.load(open(o.json)) if os.path.exists(o.json) else []
                    with open(o.json, "w") as f:
                        json.dump(known + [results[-1]], f, indent=1)
    if len(results) > 1:
        print("\nIn short (new against old: size, pack, unpack, memory to pack, memory to unpack)")
        for r in results:
            a, b = r["builds"][0], r["builds"][-1]
            change = lambda f: f"{100 * (f(b) / f(a) - 1):+7.2f} %"
            middle = lambda what, i: lambda x: statistics.median(y[i] for y in x[what])
            most = lambda what, i: lambda x: max(y[i] for y in x[what])
            print(f"{r['set']:14}-{r['level']} {change(lambda x: x['size'])} {change(middle('pack', 0))} {change(middle('unpack', 0))} "
                  f"{change(most('pack', 2))} {change(most('unpack', 2))}")
    if wrong := [f"{b['name']} at -{r['level']}: {r['set']}" for r in results for b in r["builds"] if not b["good"]]:
        print("\nWRONG: what was unpacked differs from the original: " + ", ".join(wrong))
    return int(bool(wrong))


def one_set(o, name, source, level, threads):
    builds = []
    for text in o.builds:
        exe, *settings = text.split()
        builds.append(dict(name=os.path.basename(exe) + "".join(" " + s for s in settings), exe=os.path.abspath(exe),
                           settings=dict(s.split("=", 1) for s in settings), pack=[], unpack=[]))
    limit = ["-t", str(threads)] if threads else []
    work = tempfile.mkdtemp(prefix="furl-trial-", dir=o.work)
    try:
        for turn in range(o.n):
            order = builds if turn % 2 == 0 else builds[::-1]
            for b in order:
                archive, folder = os.path.join(work, "a.furl"), os.path.join(work, "out")
                b["pack"].append(run([b["exe"], "a", "-q", f"-{level}", *limit, archive, source], b["settings"]))
                b["size"] = os.path.getsize(archive)
                if turn == 0:
                    b["digest"] = digest(archive)
                os.mkdir(folder)
                b["unpack"].append(run([b["exe"], "x", "-q", "-y", *limit, archive, "-o", folder], b["settings"]))
                if turn == 0:
                    b["good"] = same(source, os.path.join(folder, os.path.basename(source)))
                os.remove(archive)
                shutil.rmtree(folder)
    finally:
        shutil.rmtree(work, ignore_errors=True)
    for b in builds:
        del b["exe"]
    return dict(set=name, level=int(level), threads=threads, builds=builds)


def show(r):
    pair = lambda f: " / ".join(f(b) for b in r["builds"])
    middle = lambda what, i=0: pair(lambda b: f"{statistics.median(x[i] for x in b[what]):.3f}")
    best = lambda what: pair(lambda b: f"{min(x[0] for x in b[what]):.3f}")
    most = lambda what, i: pair(lambda b: f"{max(x[i] for x in b[what]) / 1e6:,.0f}")
    alike = "the same archive" if len({b["digest"] for b in r["builds"]}) == 1 else pair(lambda b: f"{b['size']:,}")
    print(f"| {r['set']} -{r['level']} | {r['threads'] or 'all'} | {pair(lambda b: format(b['size'], ',')) if alike != 'the same archive' else format(r['builds'][0]['size'], ',') + ', the same'} "
          f"| {middle('pack')} ({best('pack')}) | {middle('unpack')} ({best('unpack')}) | {most('pack', 2)} ({most('pack', 3)}) | {most('unpack', 2)} ({most('unpack', 3)}) "
          f"| {pair(lambda b: 'good' if b['good'] else 'WRONG')} | cpu {middle('pack', 1)}, {middle('unpack', 1)} |", flush=True)


def main():
    if sys.argv[1:2] == ["--run"]:
        return measure(argparse.Namespace(**json.loads(sys.argv[2])))
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("builds", nargs="+")
    a.add_argument("--sets")
    a.add_argument("--levels", default="2,3")
    a.add_argument("-n", type=int, default=5)
    a.add_argument("--threads")
    a.add_argument("--work", default=tempfile.gettempdir())
    a.add_argument("--data")
    a.add_argument("--json")
    a.add_argument("--limit", type=float, default=590)
    o = a.parse_args()
    print("| set | threads | archive | pack s, middle (best) | unpack s | peak pack MB, used (asked for) | peak unpack MB | compared | processor s |")
    print("|---|---:|---:|---:|---:|---:|---:|---|---|", flush=True)
    sys.exit(benchlock.run_alone([sys.executable, os.path.abspath(__file__), "--run", json.dumps(vars(o))], o.limit, 40.0))


if __name__ == "__main__":
    sys.exit(main())
