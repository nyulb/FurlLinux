"""Tables of numbers for trials with `codec/columns`, made up and always the same. The sets hardly have any, and none whose rows come again.

    python bench/tables.py FOLDER

What docs/RESEARCH.md says about made-up tables ("Tables of numbers") was measured with tables like these. 35 MB, a few seconds.
"""
import math
import struct
import sys
from pathlib import Path
from random import Random

ROWS = 100_000


def packed(form, rows):
    """All rows, one after the other, without gaps."""
    row = struct.Struct("<" + form)
    return b"".join(row.pack(*x) for x in rows)


def walk(r, start, step, digits):
    """A number that goes up and down a little all the time, with so many decimals."""
    while True:
        start += r.gauss(0, step)
        yield round(start, digits)


def gps(r):
    """Time in milliseconds, position, height and speed."""
    now, north, east, height = 1_700_000_000_000, walk(r, 48.1, 2e-5, 7), walk(r, 11.5, 3e-5, 7), walk(r, 520, 0.2, 1)
    for _ in range(ROWS):
        now += r.randrange(990, 1011)
        yield now, next(north), next(east), next(height), round(abs(r.gauss(1.4, 0.4)), 2)


def prices(r):
    """Every minute the first, highest, lowest and last price, and how many pieces."""
    first = 100.0
    for i, last in zip(range(ROWS), walk(r, 100, 0.05, 2)):
        high, low = max(first, last) + abs(r.gauss(0, 0.03)), min(first, last) - abs(r.gauss(0, 0.03))
        yield 1_600_000_000 + 60 * i, first, round(high, 2), round(low, 2), last, int(r.lognormvariate(7, 1)), 0
        first = last


def volts(r):
    """Four channels of an instrument with 12 bits."""
    channels = [walk(r, 2048, 30, 0) for _ in range(4)]
    return ([next(c) % 4096 * (3.3 / 4095) for c in channels] for _ in range(ROWS))


def points(r):
    """Millimetres, and a colour."""
    colour = [walk(r, 128, 20, 0) for _ in range(3)]
    for _ in range(ROWS):
        place = [round(r.gauss(0, s), 3) for s in (50, 50, 3)]
        yield *place, *(int(next(c) % 256) for c in colour), 0


def temperatures(r):
    """One a minute, with one decimal."""
    return ((round(20 + 5 * math.sin(i / 5000) + r.gauss(0, 0.1), 1),) for i in range(2 * ROWS))


def keys(r):
    """Sorted ones, what they refer to, a size and a kind."""
    key = 0
    for _ in range(ROWS):
        key += r.randrange(1, 9)
        yield key, r.randrange(ROWS), int(r.expovariate(1 / 900)), r.randrange(7), 0


def noise(r):
    """Nothing to be found."""
    return ([r.gauss(0, 1) for _ in range(3)] for _ in range(ROWS))


def track(r, count):
    """Rows of 24 bytes for tables in which something comes again."""
    now = [1_700_000_000_000, 481_000_000, 115_000_000]
    for _ in range(count):
        now = [now[0] + r.randrange(995, 1006), *(x + r.randrange(-300, 301) for x in now[1:])]
        yield now[0], now[1] / 1e7, now[2] / 1e7


def again(r, different, longest=12):
    """Stretches of rows out of so many different ones."""
    rows = list(track(r, different))
    out = []
    while len(out) < 150_000:
        n = r.randint(1, longest)
        at = r.randrange(different - n)
        out += rows[at:at + n]
    return out[:150_000]


def versions(r, count, changed):
    """So many versions of a table, with so many percent of the rows changed in each."""
    rows = list(track(r, 150_000 // count))
    for _ in range(count):
        for time, north, east in rows:
            yield (time + r.randrange(5000), north, east) if r.randrange(100) < changed else (time, north, east)


TABLES = {
    "gps": ("qddff", gps),
    "prices": ("iddddii", prices),
    "volts": ("4f", volts),
    "points": ("3f4B", points),
    "temperatures": ("d", temperatures),
    "keys": ("IIIHH", keys),
    "noise": ("3f", noise),
    **{f"again-{n}": ("qdd", lambda r, n=n: again(r, n)) for n in (12_000, 40_000, 100_000)},
    **{f"versions-{n}-{p}": ("qdd", lambda r, n=n, p=p: versions(r, n, p)) for n, p in ((2, 10), (5, 10), (10, 2))},
}

if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    folder = Path(sys.argv[1])
    folder.mkdir(parents=True, exist_ok=True)
    for name, (form, rows) in TABLES.items():
        (folder / f"{name}.bin").write_bytes(packed(form, rows(Random(name))))
