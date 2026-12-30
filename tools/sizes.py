"""Sizes of whole archives, of one build or of two that are compared, for all sets, and whether they are good. Three archives at a time, so times
mean nothing here.

    python tools/sizes.py NEW.exe [OLD.exe] [--sets NAME,...] [--levels 2,3] [--least PERCENT]

The large folders are left out unless they are named. --least: only sets that change by so much (0.01), and in the end how many got smaller or larger.
Sets with one kind of data each (`wide`, 160 of them, half a minute) get a summary and the five that change most in each direction, or all of them with --all. With a single build they are compared with the level before.
"""
import argparse, collections, concurrent.futures, os, statistics, subprocess, sys, tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import benchlock, sets as data


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("new")
    a.add_argument("old", nargs="?")
    a.add_argument("--sets")
    a.add_argument("--levels", default="2,3")
    a.add_argument("--least", type=float, default=0.01)
    a.add_argument("--all", action="store_true")
    o = a.parse_args()
    benchlock.normal_io_priority()
    sets = data.load()
    names = data.chosen(o.sets, sets, lambda s: not s.get("small"))
    if not o.sets:
        names = [n for n in names if not n.startswith("bigfolder")]
    builds, damaged = [x for x in (o.old, o.new) if x], []

    def one(job):
        name, level, exe = job
        with tempfile.TemporaryDirectory(prefix="furl-sizes-") as work:
            archive = os.path.join(work, "a.furl")
            subprocess.run([os.path.abspath(exe), "a", f"-{level}", "-q", archive, data.path_of(name, sets)], check=True)
            if subprocess.run([os.path.abspath(exe), "t", "-q", archive]).returncode:
                damaged.append(f"{name} at -{level} by {exe}")
            return os.path.getsize(archive)

    jobs = [(n, level, exe) for level in o.levels.split(",") for n in names for exe in builds]
    with concurrent.futures.ThreadPoolExecutor(3) as pool:
        sizes = dict(zip(jobs, pool.map(one, jobs)))
    kinds = collections.defaultdict(list)
    for n in names:
        if "of" in sets[n]:
            kinds[sets[n]["of"]].append(n)
    names = [n for n in names if "of" not in sets[n]]
    for level in o.levels.split(","):
        for of, list_ in kinds.items():
            summary(of, list_, level, sizes, o, sets)
        if not names:
            continue
        better = worse = 0
        for n in names:
            new, old = sizes[n, level, o.new], sizes[n, level, o.old or o.new]
            change = 100 * (new / old - 1)
            better += change < -o.least
            worse += change > o.least
            if not o.old or abs(change) >= o.least:
                print(f"-{level} {n:14}{sets[n]['role']:6}{new:>13,}" + (f"{new - old:>+12,}{change:>+9.3f} %" if o.old else ""))
        if o.old:
            print(f"-{level}: {better} smaller, {worse} larger, {len(names) - better - worse} the same (within {o.least} %)")
    if damaged:
        sys.exit("DAMAGED: " + ", ".join(damaged))


def summary(of, names, level, sizes, o, sets):
    """Every kind counts the same, however much there is of it: the middle, and the mean of all proportions."""
    now = {n: sizes[n, level, o.new] for n in names}
    text = f"-{level} {of}: {len(names)} kinds, {sum(now.values()):,} bytes"
    levels = o.levels.split(",")
    # against the other build, or against the level before
    before = {n: sizes[n, level, o.old] for n in names} if o.old else {n: sizes[n, levels[levels.index(level) - 1], o.new] for n in names} if level != levels[0] else None
    if before:
        change = {n: 100 * (now[n] / before[n] - 1) for n in names}
        mean = 100 * (statistics.geometric_mean([1 + c / 100 for c in change.values()]) - 1)
        all_of = 100 * (sum(now.values()) / sum(before.values()) - 1)
        smaller, larger = (sum(f(c) for c in change.values()) for f in (lambda c: c < -o.least, lambda c: c > o.least))
        text += f", {all_of:+.2f} % in all, mean {mean:+.2f} %, middle {statistics.median(change.values()):+.2f} %, {smaller} smaller, {larger} larger, worst {max(change.values()):+.2f} %"
    print(text)
    if not before or sets[names[0]]["role"] == "blind":
        return
    order = sorted(names, key=lambda n: change[n])
    shown = order if o.all else [n for i, n in enumerate(order) if (i < 5 or i >= len(order) - 5) and abs(change[n]) > o.least]
    for n in shown:
        print(f"   {n[len(of) + 1:]:24}{now[n]:>12,}{now[n] - before[n]:>+11,}{change[n]:>+9.2f} %")


main()
