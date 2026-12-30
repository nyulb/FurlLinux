"""Fair comparison of Furl, 7-Zip, zstd and CompressionAlgo on the same input: size, time to pack and to unpack, memory.

    python bench/compare.py [-n RUNS] [--reuse | --quick] [--slow] [--mmt N] [--levels 1,2,3,4] [--tools WORD,...] [--cores N] [--furl PATH] [--7z PATH] [--zstd PATH]
                            [--algo PATH] [--programs FOLDER] [--threads N]
                            [--out table.md] [--json FILE] input...

Inputs are files or folders, or names of sets in bench/sets.json. For each of them the last line says whether -2 reaches the goal: smaller than 7-Zip
-mx9, and quicker than zstd at its default in both directions (best times).

For checks while something is being worked on, results of the other tools need not be measured again. They are kept in bench/others.json, and used as long as
an input has the same name, size and number of files, and they were measured with as many processors, the same --threads and --mmt, and the virus scanner on or off as it is now. --reuse takes those of the slow ones from there, zstd at its default takes turns with Furl. --quick
takes all of them from there and only runs Furl: then their times are a rough guide, because the PC was in another state. What is missing there is
measured and written down. Numbers for the documentation come from runs without either.

zstd only knows single files, so for a folder it works together with the tar.exe of Windows, connected
by a pipe: tar | zstd to pack, zstd | tar to unpack. CompressionAlgo (--algo, bench/compressionalgo/build.sh makes the program) knows single files as well,
but no pipes: for a folder there is a TAR first, on the same disk, and the time counts. The tools take turns, run one at a time a little above normal priority (tools/benchlock.py), read from and
write to the same disk, and everything unpacked is compared with the original. Files are in the system's cache for all
of them. The best and the middle one of all runs are shown; slow settings run less often. --slow adds the strongest
settings of the other tools. --programs takes zstd from a folder that `bench/public.py programs FOLDER` has filled, and adds xz, Brotli, LZ4 and ZPAQ from there, and the methods BZip2 and PPMd of 7-Zip.
--threads tells every program how many threads it may use; without it each does what it does by default. Windows Defender decides how long many small files take, and Windows switches it on again by itself: every
result says whether it was on, and is not valid if that has changed meanwhile. All tools get the processors that this script may use, and the results say how many; --cores gives them only so many
of these cores, with both of their threads. --tools only measures those with one of the words in their names, and leaves the numbers of all others in --json as they are, if these had as many
processors: for tools that need so much memory that they have to run by themselves. --json brings a file with the numbers up to date, from which bench/evidence.py draw the charts.
It has the version of every program and the command it was given as well.
"""
import argparse, ctypes, json, os, shutil, statistics, subprocess, sys, tempfile, time
from ctypes import wintypes

sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "tools"))
import benchlock, sets as data
from alike import same


class Counters(ctypes.Structure):
    _fields_ = [("cb", wintypes.DWORD), ("faults", wintypes.DWORD)] + [
        (n, ctypes.c_size_t) for n in ("peak_ws", "ws", "a", "b", "c", "d", "pagefile", "peak_pagefile")]


def run(commands):
    """Wall time, processor time and peak memory of programs that are connected by pipes. What the last one says is not wanted, unless its last word is ">FILE"."""
    *before, final = commands
    to = open(final[-1][1:], "wb") if final[-1].startswith(">") else subprocess.DEVNULL
    commands = [*before, final[:-1] if final[-1].startswith(">") else final]
    start = time.perf_counter()
    running, source = [], subprocess.DEVNULL
    for i, command in enumerate(commands):
        last = i + 1 == len(commands)
        p = subprocess.Popen(command, stdin=source, stdout=to if last else subprocess.PIPE,
                             stderr=subprocess.PIPE if last else subprocess.DEVNULL, creationflags=subprocess.ABOVE_NORMAL_PRIORITY_CLASS)
        if i:
            source.close()  # it belongs to the new program alone, which notices when the other one ends
        source = p.stdout
        running.append(p)
    error = running[-1].stderr.read()
    codes = [p.wait() for p in running]
    wall = time.perf_counter() - start
    if to != subprocess.DEVNULL:
        to.close()
    if any(codes):
        sys.exit(f"{commands} failed: {error.decode('utf-8', 'replace')[-500:]}")
    kernel = ctypes.WinDLL("kernel32")
    kernel.GetProcessTimes.argtypes = [ctypes.c_void_p] + [ctypes.c_void_p] * 4
    psapi = ctypes.WinDLL("psapi")
    psapi.GetProcessMemoryInfo.argtypes = [ctypes.c_void_p, ctypes.c_void_p, wintypes.DWORD]
    cpu = peak = 0
    for p in running:
        t = [ctypes.c_ulonglong() for _ in range(4)]
        kernel.GetProcessTimes(int(p._handle), *[ctypes.byref(x) for x in t])
        memory = Counters(cb=ctypes.sizeof(Counters))
        psapi.GetProcessMemoryInfo(int(p._handle), ctypes.byref(memory), memory.cb)
        cpu += (t[2].value + t[3].value) / 1e7
        peak += memory.peak_ws
    return wall, cpu, peak


def steps(commands):
    """The same for steps that follow each other: times are added up, and the most memory is that of the largest step."""
    took = [run(c) for c in commands]
    return sum(t[0] for t in took), sum(t[1] for t in took), max(t[2] for t in took)


def version_of(program):
    """What a program says about itself."""
    beside = os.path.join(os.path.dirname(program), "version.txt")
    if os.path.exists(beside):
        with open(beside, encoding="utf-8") as f:
            return f.read().strip()
    try:
        said = subprocess.run([program] if "7z" in os.path.basename(program).lower() else [program, "--version"], capture_output=True, text=True).stdout
    except OSError:
        return "unknown"
    first = next((line.strip(" *") for line in said.splitlines() if line.strip()), "unknown")
    return first.split(" : ")[0].split(", by ")[0]


def size_of(path):
    if os.path.isfile(path):
        return os.path.getsize(path), 1
    total = files = 0
    for folder, _, names in os.walk(path):
        for n in names:
            total += os.path.getsize(os.path.join(folder, n))
            files += 1
    return total, files


def allowed():
    """The processors that this script and all that it starts may use. Others can limit that, and Python does not notice."""
    ours, all_of_them = ctypes.c_size_t(), ctypes.c_size_t()
    k32 = benchlock.k32
    k32.GetProcessAffinityMask.argtypes = [wintypes.HANDLE, ctypes.c_void_p, ctypes.c_void_p]
    k32.GetProcessAffinityMask(k32.GetCurrentProcess(), ctypes.byref(ours), ctypes.byref(all_of_them))
    return [i for i in range(64) if ours.value >> i & 1]


# the one that --mmt is for
LIMITED = "7-Zip -mx9"


def processors():
    return len(allowed())


def goal(results):
    """What the default level still lacks: nothing if the goal is reached. None if there is nothing to compare with."""
    of = lambda *names: next((results[n] for n in names if n in results), None)
    furl, seven, zstd = of("Furl -2 (default)"), of("7-Zip -mx9"), of("zstd (default, -3)", "tar + zstd (default, -3)")
    if not (furl and seven and zstd):
        return None
    missing = []
    for what, ours, theirs in (("larger than 7-Zip", furl["size"], seven["size"]), ("longer than zstd to pack", min(furl["pack"]), min(zstd["pack"])),
                               ("longer than zstd to unpack", min(furl["unpack"]), min(zstd["unpack"]))):
        if ours >= theirs:
            missing.append(f"{100 * (ours / theirs - 1):.1f} % {what}")
    return missing


def stored(path, name, raw, files, limit=0, mmt=None, scan=None):
    """Results of the other tools for the same input, measured under the same conditions: with as many processors as there are now, as many threads for each program, and the virus scanner as it is."""
    if not os.path.exists(path):
        return {}
    with open(path, encoding="utf-8") as f:
        x = json.load(f)["inputs"].get(name, {})
    if (x.get("bytes"), x.get("files"), x.get("threads"), x.get("limit", 0), x.get("scanner")) != (raw, files, processors(), limit, scan or scanner()):
        return {}
    # the best and the middle time are all that is left of the runs: like this they come out of `min` and `median` again as they were
    times = lambda x: [x[0], x[1], x[1]]
    return {tool: dict(size=t["size"], pack=times(t["pack"]), unpack=times(t["unpack"]), memory=t["memory"][0] * 1e6, memory_x=t["memory"][1] * 1e6, runs=0, count=t["runs"],
                       cpu=t.get("cpu"), mmt=t.get("mmt"), version=t.get("version"), command=t.get("command"))
            for tool, t in x["tools"].items() if tool != LIMITED or t.get("mmt") == mmt}


def is_limited_otherwise(path, name, limit):
    """Whether there are numbers of this input with another limit. They stay: whoever measures with a single thread for once must not take away what everybody else compares with."""
    if not os.path.exists(path):
        return False
    with open(path, encoding="utf-8") as f:
        x = json.load(f)["inputs"].get(name)
    return x is not None and x.get("limit", 0) != limit


def write_down(path, name, raw, files, results, o):
    """The numbers of one input, in place of older ones."""
    everything = {"inputs": {}}
    if os.path.exists(path):
        with open(path, encoding="utf-8") as f:
            everything = json.load(f)
    version = subprocess.run([o.furl, "--version"], capture_output=True, text=True).stdout.strip()
    rounded = lambda times: [round(min(times), 3), round(statistics.median(times), 3)]
    tools = {tool: dict(size=r["size"], pack=rounded(r["pack"]), unpack=rounded(r["unpack"]), memory=[round(r["memory"] / 1e6), round(r["memory_x"] / 1e6)],
                        runs=r.get("count") or len(r["pack"]), **{k: r[k] for k in ("cpu", "mmt", "version", "command") if r.get(k)}) for tool, r in results.items()}
    new = dict(bytes=raw, files=files, furl=version, day=time.strftime("%Y-%m-%d"), threads=processors(), scanner=scanner(), tools=tools, **({"limit": o.threads} if o.threads else {}))
    old = everything["inputs"].get(name, {})
    is_furl = lambda tool: tool.startswith("Furl")
    if o.tools and all(old.get(x) == new.get(x) for x in ("bytes", "files", "threads", "scanner", "limit")):
        kept = old["tools"]
        if not any(map(is_furl, tools)):
            new["furl"] = old["furl"]  # those of Furl are from there
        elif old["furl"] != version and any(map(is_furl, kept)):
            # there is one version for all of them, so nobody may take numbers of an older one for its own
            gone = [t for t in kept if is_furl(t) and t not in tools]
            kept = {t: r for t, r in kept.items() if not is_furl(t)}
            if gone:
                print(f"{name}: {', '.join(gone)} had been measured with {old['furl']} and must be measured again", flush=True)
        new["tools"] = {**kept, **tools}
    everything["inputs"][name] = new
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        json.dump(everything, f, indent=1)
        f.write("\n")


def scanner():
    """Whether Windows Defender looks at files while they are used: "on", "off", or "unknown". It decides how long many small files take, and Windows
    switches it on again by itself."""
    env = {k: v for k, v in os.environ.items() if k.upper() != "PSMODULEPATH"}  # that of another PowerShell keeps this one from finding its own
    ask = ["powershell.exe", "-NoProfile", "-Command", "(Get-MpComputerStatus).RealTimeProtectionEnabled"]
    said = subprocess.run(ask, capture_output=True, text=True, env=env).stdout.strip().lower()
    return {"true": "on", "false": "off"}.get(said, "unknown")


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    a.add_argument("inputs", nargs="+")
    a.add_argument("-n", type=int, default=9)
    a.add_argument("--mmt", type=int, help="threads for 7-Zip -mx9: each of them takes 1.4 GB of memory if a folder is large")
    a.add_argument("--slow", action="store_true")
    a.add_argument("--reuse", action="store_true")
    a.add_argument("--quick", action="store_true")
    a.add_argument("--levels", default="1,2,3", help="4 is Ultra, if this Furl has it")
    a.add_argument("--tools")
    a.add_argument("--others", default=os.path.join(root, "bench", "others.json"))
    a.add_argument("--cores", type=int, default=0)
    a.add_argument("--furl", default=os.path.join(root, "target", "release", "furl.exe"))
    a.add_argument("--7z", dest="seven", default=r"C:\Program Files\7-Zip\7z.exe")
    a.add_argument("--zstd", default=shutil.which("zstd") or "")
    a.add_argument("--algo", default="", help="CompressionAlgo's fast.exe, see bench/compressionalgo/build.sh")
    a.add_argument("--programs", help="a folder with zstd.exe, xz.exe, brotli.exe, lz4.exe and zpaq.exe")
    a.add_argument("--threads", type=int, default=0)
    a.add_argument("--work", default=tempfile.gettempdir())
    a.add_argument("--out")
    a.add_argument("--json")
    o = a.parse_args()
    if o.programs:
        o.zstd = os.path.join(o.programs, "zstd.exe")
    benchlock.normal_io_priority()
    if o.cores:  # inherited by everything that is started from here
        k32 = benchlock.k32
        k32.SetProcessAffinityMask.argtypes = [wintypes.HANDLE, ctypes.c_size_t]
        k32.SetProcessAffinityMask(k32.GetCurrentProcess(), sum(1 << i for i in allowed()[:2 * o.cores]))

    # Steps to pack and to unpack, end of the name; {i} input, {p} folder it is in, {n} its name, {o} archive, {d} empty folder.
    # A step is a program, or several that are connected by pipes. With tar, the first steps are for a file and the second ones for a folder.
    tar = os.path.join(os.environ.get("SystemRoot", r"C:\Windows"), "System32", "tar.exe")
    limit = lambda word: [f"{word}{o.threads}"] if o.threads else []
    own = ["-t", str(o.threads)] if o.threads else []  # Furl wants it as a word of its own
    furl = lambda level: ([[[o.furl, "a", "-q", level, *own, "{o}.furl", "{i}"]]], [[[o.furl, "x", "-q", "-y", *own, "{o}.furl", "-o", "{d}"]]], ".furl")
    seven = lambda *s: ([[[o.seven, "a", *s, *limit("-mmt="), "-bso0", "-bsp0", "-y", "{o}.7z", "{i}"]]], [[[o.seven, "x", *limit("-mmt="), "-bso0", "-bsp0", "-y", "{o}.7z", "-o{d}"]]], ".7z")
    zstd = lambda *s: (([[[o.zstd, "-q", "-f", *s, "{i}", "-o", "{o}.zst"]]],
                        [[[tar, "-cf", "-", "-C", "{p}", "{n}"], [o.zstd, "-q", "-f", *s, "-", "-o", "{o}.zst"]]]),
                       ([[[o.zstd, "-q", "-f", "-d", "{o}.zst", "-o", "{d}/{n}"]]], [[[o.zstd, "-q", "-d", "-c", "{o}.zst"], [tar, "-xf", "-", "-C", "{d}"]]]), ".zst")
    # those that write to their output; like zstd they get folders from tar
    stream = lambda name, end, *s: (([[[o.programs + f"/{name}.exe", *s, "-c", "{i}", ">{o}" + end]]],
                                     [[[tar, "-cf", "-", "-C", "{p}", "{n}"], [o.programs + f"/{name}.exe", *s, "-c", ">{o}" + end]]]),
                                    ([[[o.programs + f"/{name}.exe", "-d", "-c", "{o}" + end, ">{d}/{n}"]]],
                                     [[[o.programs + f"/{name}.exe", "-d", "-c", "{o}" + end], [tar, "-xf", "-", "-C", "{d}"]]]), end)
    zpaq = lambda *s: ([[[o.programs + "/zpaq.exe", "a", "{o}.zpaq", "{i}", *s, *limit("-t")]]], [[[o.programs + "/zpaq.exe", "x", "{o}.zpaq", "{i}", "-to", "{d}/{n}", *limit("-t")]]], ".zpaq")
    algo = (([[[o.algo, "c", "{i}", "{o}.fst"]]], [[[tar, "-cf", "{o}.tar", "-C", "{p}", "{n}"]], [[o.algo, "c", "{o}.tar", "{o}.fst"]]]),
            ([[[o.algo, "d", "{o}.fst", "{d}/{n}"]]], [[[o.algo, "d", "{o}.fst", "{o}.tar"]], [[tar, "-xf", "{o}.tar", "-C", "{d}"]]]), ".fst")
    tools = [(n, *t) for l, n, *t in (("1", "Furl -1", furl("-1"), 1), ("2", "Furl -2 (default)", furl("-2"), 1), ("3", "Furl -3", furl("-3"), .5), ("4", "Furl -4", furl("-4"), .5)) if l in o.levels.split(",")]
    if o.zstd and o.threads:
        tools += [("zstd (default, -3)", zstd(*limit("-T")), 1), ("zstd -19", zstd("-19", *limit("-T")), .12)]
    elif o.zstd:
        tools += [("zstd (default, -3)", zstd(), 1), ("zstd -T0", zstd("-T0"), 1), ("zstd -1", zstd("-1"), 1),
                  ("zstd -19 -T0", zstd("-19", "-T0"), .12)]
    tools += [("7-Zip (default, -mx5)", seven("-mx5"), .12), (LIMITED, seven("-mx9", *([f"-mmt={o.mmt}"] if o.mmt else [])), .01)]
    if o.algo:
        tools += [("CompressionAlgo", algo, .01)]
        os.environ["OMP_NUM_THREADS"] = str(o.threads or processors())  # it does not notice a limit itself
    if o.slow:
        if o.zstd:
            tools += [("zstd --ultra -22 -T0", zstd("--ultra", "-22", "-T0"), .01)]
        tools += [("7-Zip -mx9, one solid block", seven("-mx9", "-ms=on", "-md=256m"), .01)]

    if o.programs:
        tools += [("lz4 (default, -1)", stream("lz4", ".lz4", "-q", *limit("-T")), .5), ("xz (default, -6)", stream("xz", ".xz", "-q", *limit("-T")), .01), ("brotli (default, -11)", stream("brotli", ".br"), .01),
                  ("7-Zip BZip2 -mx9", seven("-mx9", "-m0=BZip2"), .01), ("7-Zip PPMd -mx9", seven("-mx9", "-m0=PPMd"), .01), ("zpaq -m5", zpaq("-m5"), .01)]
    if o.tools:
        tools = [t for t in tools if any(word in t[0] for word in o.tools.split(","))]
    of = lambda name: o.furl if name.startswith("Furl") else o.seven if name.startswith("7-Zip") else o.algo if name == "CompressionAlgo" else o.zstd
    program = lambda name: f"{o.programs}/{name.split()[0]}.exe" if name.split()[0] in ("lz4", "xz", "brotli", "zpaq") else of(name)
    versions = {p: version_of(p) for p in {program(name) for name, *_ in tools}}
    lines, verdicts, sets = [", ".join(f"{os.path.basename(p)}: {v}" for p, v in sorted(versions.items())) + f"; {processors()} threads", ""], [], data.load()
    print(lines[0] + "\n", flush=True)
    for source in o.inputs:
        label = source if source in sets and not os.path.exists(source) else os.path.basename(os.path.abspath(source))
        source = os.path.abspath(data.path_of(source, sets) if label == source and source in sets else source)
        raw, files = size_of(source)
        before, scan = processors(), scanner()
        known = stored(o.others, label, raw, files, o.threads, o.mmt, scan)
        work = tempfile.mkdtemp(prefix="furl-compare-", dir=o.work)
        try:
            results = {}
            for name, (pack, unpack, end), share in tools:
                version = versions[program(name)]
                if isinstance(pack, tuple):
                    pack, unpack = pack[os.path.isdir(source)], unpack[os.path.isdir(source)]
                    name = f"tar + {name}" if os.path.isdir(source) else name
                ours = name.startswith("Furl")
                if name in known and not ours and (o.quick or (o.reuse and "zstd (default" not in name)):
                    results[name] = known[name]
                    continue
                said = " | ".join(" ".join([os.path.basename(c[0]), *c[1:]]) for c in pack[-1])
                results[name] = dict(pack=[], unpack=[], size=0, memory=0, runs=max(1, round(o.n * share)), commands=(pack, unpack, end), version=version, command=said, **({"mmt": o.mmt} if name == LIMITED and o.mmt else {}))
            for turn in range(o.n):
                for name, r in results.items():
                    if turn >= r["runs"]:
                        continue
                    pack, unpack, end = r["commands"]
                    archive = os.path.join(work, "archive")
                    folder = os.path.join(work, "unpacked")
                    os.mkdir(folder)
                    fill = lambda what: [[[x.format(i=source, p=os.path.dirname(source), o=archive, d=folder, n=os.path.basename(source)) for x in c] for c in step] for step in what]
                    wall, cpu, memory = steps(fill(pack))
                    r["pack"].append(wall)
                    r["cpu"] = cpu
                    r["memory"] = memory
                    r["size"] = os.path.getsize(archive + end)
                    if os.path.exists(archive + ".tar"):
                        os.remove(archive + ".tar")
                    wall, cpu, r["memory_x"] = steps(fill(unpack))
                    r["unpack"].append(wall)
                    if os.listdir(folder) != [os.path.basename(source)] or not same(source, os.path.join(folder, os.path.basename(source))):
                        sys.exit(f"{name}: what was unpacked differs from the original in run {turn + 1}")
                    for x in (end, ".tar"):
                        if os.path.exists(archive + x):
                            os.remove(archive + x)
                    shutil.rmtree(folder)
            title = f"{label}: {raw:,} bytes" + (f" in {files:,} files" if files > 1 else "")
            lines += [f"### {title}", "", "| | size | of original | pack: best / middle | MB/s | unpack: best / middle | MB/s | memory pack / unpack |", "|---|---:|---:|---:|---:|---:|---:|---:|"]
            for name, r in results.items():
                p, u = min(r["pack"]), min(r["unpack"])
                lines.append(f"| {name}{'' if r['runs'] else ' *'} | {r['size']:,} | {100 * r['size'] / raw:.2f} % | {p:.3f} / {statistics.median(r['pack']):.3f} s | {raw / p / 1e6:,.0f} | "
                             f"{u:.3f} / {statistics.median(r['unpack']):.3f} s | {raw / u / 1e6:,.0f} | {r['memory'] / 1e6:,.0f} / {r['memory_x'] / 1e6:,.0f} MB |")
            lines.append("")
            print("\n".join(lines[-len(results) - 5:]), flush=True)
            if any(not r["runs"] for r in results.values()):
                print("* measured at another time\n")
            if (missing := goal(results)) is not None:
                verdicts.append(f"{label:14}" + ("the goal is reached" if not missing else "not there yet: " + ", ".join(missing)))
                print(verdicts[-1] + "\n", flush=True)
            if processors() != before:
                print(f"NOT VALID: first there were {before} processors, then {processors()}", flush=True)
                continue
            if scanner() != scan:
                print(f"NOT VALID: the virus scanner was {scan} in the beginning and is {scanner()} now", flush=True)
                continue
            print(f"virus scanner: {scan}\n", flush=True)
            if o.json:
                write_down(o.json, label, raw, files, results, o)
            others = {n: r for n, r in results.items() if not n.startswith("Furl")}
            if not o.cores and any(r["runs"] for r in others.values()) and not is_limited_otherwise(o.others, label, o.threads):
                write_down(o.others, label, raw, files, {**known, **others}, o)
        finally:
            shutil.rmtree(work, ignore_errors=True)
    if len(verdicts) > 1:
        print("\n".join(["In short:", *verdicts]))
    if o.out:
        with open(o.out, "w", encoding="utf-8") as f:
            f.write("\n".join(lines))


if __name__ == "__main__":
    main()
