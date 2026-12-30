"""Shows how much memory a run of Furl has in use from beginning to end, and what it is for at the moment when that is most.

    cargo build --profile quick -p furl-cli --features trace
    set FURL_TRACE=log.txt, run target/quick/furl.exe, then: python tools/ram.py log.txt [COLUMNS]

"In use" is what Furl's own blocks take (base/memory.rs), named after the stage that has asked for them; "kept" waits for whoever asks next; arenas are the memory of the
direct way. All of them count with what was asked for, touched or not. The rest of the working set is files that are mapped, small things, stacks and the program itself.
"""
import sys

rows = [l.rstrip("\n").split("\t") for l in open(sys.argv[1] + ".ram")]
columns = int(sys.argv[2]) if len(sys.argv) > 2 else 60
course = [[float(x) for x in r[1:]] for r in rows if r[0] == "at"]
at, most = next((float(r[1]), int(r[2])) for r in rows if r[0] == "most")
kinds = {}
for r in rows:
    if r[0] == "stage":
        kinds.setdefault(r[1], []).append((int(r[2]), int(r[3])))
stages = sorted(((sum(s * n for s, n in x), sum(n for _, n in x), name) for name, x in kinds.items()), reverse=True)
end = course[-1][0]
nearest = min(course, key=lambda x: abs(x[0] - at))
mb = lambda x: f"{x / 1e6:8,.0f}"
print(f"most of all at {at:.0f} of {end:.0f} ms: working set {mb(most)} MB, its own part {mb(nearest[2])}, asked for {mb(nearest[3])}; "
      f"blocks in use {mb(nearest[4])}, kept {mb(nearest[5])}, arenas {mb(nearest[6])}")
for size, count, name in stages:
    if size > most / 200:
        largest = sorted(kinds[name], key=lambda x: -x[0] * x[1])[:6]
        print(f"    {name:18}{mb(size)} MB in {count:5} blocks: " + ", ".join(f"{n} x {s / 1e6:.1f}" for s, n in largest))
print(f"\none column = {end / columns:.1f} ms, highest number = {mb(max(x[1] for x in course))} MB of working set")
top = max(max(x[1:]) for x in course)
for name, i in (("working set", 1), ("its own part", 2), ("asked for", 3), ("blocks in use", 4), ("kept", 5), ("arenas", 6)):
    v = [0.0] * columns
    for x in course:
        k = min(columns - 1, int(x[0] / end * columns))
        v[k] = max(v[k], x[i])
    print(f"{name:14}|" + "".join(" " if x < top / 100 else str(min(9, int(10 * x / top))) for x in v) + f"| {mb(max(v))} MB")
