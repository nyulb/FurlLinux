"""Draws the graphs for bench/evidence.py: plain bars that begin at zero, with a number on each, because people have to understand them at first sight. Furl has a colour, everything else is there to compare with.

SVG files for light and for dark pages, without anything that has to be installed. After a change look at them: numbers can run into each other.
"""
from xml.sax.saxutils import escape

# Furl's coral from the app, one step for each background; all others from the usual greys
THEMES = {
    "light": dict(furl="#e0562a", other="#8d939a", ink="#191919", second="#5c6167", line="#c9ccd0"),
    "dark": dict(furl="#ff7a4d", other="#6b7178", ink="#efefef", second="#a0a6ad", line="#454b52"),
}
WIDTH, LEFT, GAP = 880, 104, 22
BAR, ROW = 12, 20
VALUE = 64  # room for the number behind a bar


def number(v, unit):
    """With three digits."""
    text = f"{v:,.0f}" if v >= 99.5 else f"{v:.1f}" if v >= 9.95 else f"{v:.2f}"
    return f"{text} {unit}"


def bar(x, y, w, color, high=BAR):
    """Square where it begins, round where it ends. To the left if `w` is below zero."""
    way, w = (-1 if w < 0 else 1), max(abs(w), 1.5)
    r = min(4, w / 2, high / 2)
    turn = 1 if way > 0 else 0
    return (f'<path fill="{color}" d="M{x:.1f} {y:.1f}h{way * (w - r):.1f}a{r:.1f} {r:.1f} 0 0 {turn} {way * r:.1f} {r:.1f}v{high - 2 * r:.1f}'
            f'a{r:.1f} {r:.1f} 0 0 {turn} {-way * r:.1f} {r:.1f}h{-way * (w - r):.1f}z"/>')


def words(x, y, text, kind="", end=False):
    return f'<text x="{x:.1f}" y="{y:.1f}"' + (f' class="{kind}"' if kind else "") + (' text-anchor="end"' if end else "") + f">{escape(text)}</text>"


def begin(title, below):
    return [words(0, 18, title, "title"), words(0, 37, below, "second")]


def beside(theme, title, below, heads, rows, left=112, note="Shorter bars are better"):
    """Bars from zero, some columns of them next to each other. `heads`: what a column has, and its unit. `rows`: name, whether it is Furl, a value for each column (None: there is none).
    A row without any values is a heading for those below it."""
    c, top = THEMES[theme], 74
    inside = 12 if any(values is None for _, _, values in rows) else 0
    column = (WIDTH - left - (len(heads) - 1) * GAP) / len(heads)
    out = begin(title, below) + ([words(WIDTH, 18, note, end=True)] if note else [])
    for i, (head, unit) in enumerate(heads):
        x = left + i * (column + GAP)
        out.append(words(x, top - 9, head, "head"))
        most = max(values[i] for _, _, values in rows if values and values[i] is not None)
        for k, (_, is_furl, values) in enumerate(rows):
            if not values or values[i] is None:
                continue
            y, w = top + k * ROW + (ROW - BAR) / 2, values[i] / most * (column - VALUE)
            out += [bar(x, y, w, c["furl" if is_furl else "other"]), words(x + max(w, 1.5) + 6, y + BAR - 2, number(values[i], unit), "furl" if is_furl else "value")]
        out.append(f'<path stroke="{c["line"]}" d="M{x - .5:.1f} {top}v{len(rows) * ROW}"/>')
    out += [words(inside if values else 0, top + k * ROW + ROW / 2 + 4, name, "furl" if is_furl or not values else "value") for k, (name, is_furl, values) in enumerate(rows)]
    said = "; ".join(f"{name}: " + ", ".join(f"{head.lower()} {number(v, unit)}" for (head, unit), v in zip(heads, values) if v is not None) if values else name for name, _, values in rows)
    return page(top + len(rows) * ROW + 4, theme, f"{title}{'' if title.endswith('?') else '.'} {said}", out)


def both_sides(theme, title, below, rows, series, left=196, heads=("Furl is smaller", "7-Zip is smaller")):
    """Percent below and above zero. `rows`: name and a value for each of `series`, which stand beside each other. What is below zero has Furl's colour, what is above the grey of the others."""
    c, row, room = THEMES[theme], ROW + 4, 46
    top = 74 if len(series) == 1 else 84
    values = [v for _, all_ in rows for v in all_ if v is not None]
    low, much = min(min(values), 0), max(max(values), 0)
    column = (WIDTH - left - (len(series) - 1) * GAP) / len(series)
    scale = (column - 2 * room) / (much - low)
    signed = lambda v: "same" if abs(v) < .0005 else (f"{v:+.0%}" if abs(v) >= .0095 else f"{v:+.1%}").replace("-", "\u2212").replace("%", " %")
    out = begin(title, below)
    if len(series) > 1:
        out.append(words(WIDTH, 18, f"\u2190 {heads[0]}, {heads[1][0].lower() if heads[1][1:2].islower() else heads[1][0]}{heads[1][1:]} \u2192", end=True))
    for i, name in enumerate(series):
        zero = left + i * (column + GAP) + room - low * scale
        if len(series) > 1:
            out.append(words(zero, top - 9, name, "furl middle"))
        else:
            out += [words(zero - 8, top - 9, "\u2190 " + heads[0], "furl", end=True), words(zero + 8, top - 9, heads[1] + " \u2192", "value")]
        for k, (_, all_) in enumerate(rows):
            if (v := all_[i]) is None:
                continue
            y, side = top + k * row + (row - BAR) / 2, -1 if v < 0 else 1
            out += [bar(zero + side, y, side * abs(v) * scale, c["furl" if v < 0 else "other"]), words(zero + v * scale + side * 7, y + BAR - 2, signed(v), "furl" if v < 0 else "value", end=v < 0)]
        out.append(f'<path stroke="{c["line"]}" d="M{zero:.1f} {top - 2}v{len(rows) * row + 4}"/>')
    out += [words(0, top + k * row + row / 2 + 4, name, "furl" if all_[0] < 0 else "value") for k, (name, all_) in enumerate(rows)]
    said = "; ".join(f"{name}: " + ", ".join(f"{s} {signed(v)}" for s, v in zip(series, all_) if v is not None) for name, all_ in rows)
    return page(top + len(rows) * row + 6, theme, f"{title}{'' if title.endswith('?') else '.'} {said}", out)


def page(height, theme, said, out):
    c = THEMES[theme]
    style = (f'text{{font:12px system-ui,-apple-system,"Segoe UI",sans-serif;fill:{c["second"]}}}.title{{font-size:15px;font-weight:600;fill:{c["ink"]}}}'
             f'.second{{font-size:13px}}.furl{{font-weight:600;fill:{c["ink"]}}}.value{{fill:{c["second"]}}}.head{{fill:{c["second"]}}}.middle{{text-anchor:middle}}')
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {WIDTH} {height:.0f}" width="{WIDTH}" height="{height:.0f}" role="img">'
            f'<title>{escape(said)}</title><style>{style}</style>' + "".join(out) + "</svg>\n")
