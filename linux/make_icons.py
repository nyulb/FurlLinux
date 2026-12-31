"""Draws the icons of gfx/icons.rs into a font of our own, "Furl Icons": Segoe Fluent Icons is only licensed for Windows, and Wine has none.

    python linux/make_icons.py [linux/furl-icons.ttf]

Everything stands on a grid of 16 x 16, y down, the way the app shows them; what is in the title bar is shown with 10 pixels and fills all of it. Needs fontTools."""
import math
import sys

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen

UNIT = 128  # font units per step of the grid
EM = 16 * UNIT
WIDE = 1.02  # of lines


class Drawing:
    """Lines become shapes that overlap; all of them turn the same way round, so that they add up."""

    def __init__(self):
        self.shapes = []

    def shape(self, points, hole=False):
        turn = sum(x0 * y1 - x1 * y0 for (x0, y0), (x1, y1) in zip(points, points[1:] + points[:1]))
        self.shapes.append(points if (turn > 0) != hole else points[::-1])
        return self

    def disc(self, x, y, r, hole=False):
        n = 32 if r > 1 else 14
        return self.shape([(x + r * math.cos(2 * math.pi * i / n), y + r * math.sin(2 * math.pi * i / n)) for i in range(n)], hole)

    def ring(self, x, y, r, w=WIDE):
        return self.disc(x, y, r + w / 2).disc(x, y, r - w / 2, hole=True)

    def line(self, *points, close=False, w=WIDE):
        points = list(points) + ([points[0]] if close else [])
        for (x0, y0), (x1, y1) in zip(points, points[1:]):
            far = math.hypot(x1 - x0, y1 - y0)
            dx, dy = (y0 - y1) / far * w / 2, (x1 - x0) / far * w / 2
            self.shape([(x0 + dx, y0 + dy), (x1 + dx, y1 + dy), (x1 - dx, y1 - dy), (x0 - dx, y0 - dy)])
        for x, y in points:
            self.disc(x, y, w / 2)
        return self

    def arc(self, x, y, r, start, end, w=WIDE):
        """Degrees, clockwise from the right."""
        n = max(6, int(abs(end - start) / 9))
        at = [math.radians(start + (end - start) * i / n) for i in range(n + 1)]
        inside, outside = r - w / 2, r + w / 2
        self.shape([(x + outside * math.cos(a), y + outside * math.sin(a)) for a in at]
                   + [(x + inside * math.cos(a), y + inside * math.sin(a)) for a in reversed(at)])
        for a in (at[0], at[-1]):
            self.disc(x + r * math.cos(a), y + r * math.sin(a), w / 2)
        return self

    def box(self, x0, y0, x1, y1, r=1.0, w=WIDE):
        def outline(grow):
            q, out = max(r + grow, 0.01), []
            for cx, cy, a in ((x1 - r, y0 + r, -90), (x1 - r, y1 - r, 0), (x0 + r, y1 - r, 90), (x0 + r, y0 + r, 180)):
                out += [(cx + q * math.cos(math.radians(a + 15 * i)), cy + q * math.sin(math.radians(a + 15 * i))) for i in range(7)]
            return out
        return self.shape(outline(w / 2)).shape(outline(-w / 2), hole=True)


def d():
    return Drawing()


def braces():
    g = d()
    for at, side in ((0, 1), (16, -1)):
        x = lambda v: at + side * v
        half = [(5.2, 1.5), (4.1, 1.8), (3.5, 2.7), (3.5, 6.0), (3.0, 7.3), (1.6, 8)]
        g.line(*[(x(a), b) for a, b in half], *[(x(a), 16 - b) for a, b in half[-2::-1]])
    return g


def zipped():
    g = d().line((1.2, 12.7), (1.2, 3.3), (2, 2.5), (5.6, 2.5), (7.2, 4.1), (14, 4.1), (14.8, 4.9), (14.8, 12.7), (14, 13.5), (2, 13.5), close=True)
    return g.line((9, 4.1), (9, 8.3)).line((12, 4.1), (12, 8.3)).line((9, 8.3), (12, 8.3)).line((10.5, 5), (10.5, 7), w=0.9).line((10.5, 10), (10.5, 13.5))


FOLDER = [(1, 12.7), (1, 3.1), (1.7, 2.5), (5.8, 2.5), (7.4, 4), (14.3, 4), (15, 4.7), (15, 12.8), (14.3, 13.5), (1.7, 13.5)]
SHEET = [(2.5, 1.2), (3.2, 0.6), (9, 0.6), (13.5, 5.1), (13.5, 14.8), (12.8, 15.4), (3.2, 15.4), (2.5, 14.8)]


def sheet():
    return d().line(*SHEET, close=True).line((9, 0.6), (9, 5.1), (13.5, 5.1))


def gear():
    """Six round teeth, only their outline."""
    out = []
    for i in range(180):
        a = 2 * math.pi * i / 180
        # from the bottom of a gap to the top of a tooth and back, with flat ends
        wave = max(-1.0, min(1.0, 1.7 * math.cos(6 * a + math.pi)))
        r = 6.15 + 0.95 * wave
        out.append((8 + r * math.sin(a), 8 - r * math.cos(a)))
    return d().line(*out, close=True, w=0.85).ring(8, 8, 2.3, w=0.85)


def eye():
    return d().arc(8, 13, 7.6, -155, -25).ring(8, 8.8, 2.1)


def cross(a, w=WIDE):
    return d().line((a, a), (16 - a, 16 - a), w=w).line((16 - a, a), (a, 16 - a), w=w)


def badge():
    return d().disc(8, 8, 7)


ICONS = {
    0xE72B: ("Back", d().line((15.4, 8), (0.7, 8)).line((7.4, 1.3), (0.7, 8), (7.4, 14.7))),
    0xE74A: ("Up", d().line((8, 15.4), (8, 0.7)).line((1.3, 7.4), (8, 0.7), (14.7, 7.4))),
    0xE713: ("Settings", gear()),
    0xE774: ("Language", d().ring(8, 8, 7.2).line((0.8, 8), (15.2, 8)).arc(2.6, 8, 9, -53, 53).arc(13.4, 8, 9, 127, 233)),
    0xE921: ("Minimize", d().shape([(0, 8), (16, 8), (16, 9.6), (0, 9.6)])),
    0xE922: ("Maximize", d().box(0.8, 0.8, 15.2, 15.2, w=1.6)),
    0xE923: ("Restore", d().box(0.8, 4, 12, 15.2, w=1.6).line((4, 0.8), (13.2, 0.8), (15.2, 2.8), (15.2, 12), w=1.6)),
    0xE8BB: ("Close", cross(0.8, 1.5)),
    0xE711: ("Remove", cross(3)),
    0xE710: ("Add", d().line((8, 2), (8, 14)).line((2, 8), (14, 8))),
    0xE8B7: ("Folder", d().line(*FOLDER, close=True)),
    0xE8D5: ("FolderFill", d().shape(FOLDER).line(*FOLDER, close=True)),
    0xE838: ("FolderOpen", d().line((1.5, 12.5), (1.5, 3.5), (6, 3.5), (7.5, 5), (12.5, 5), (12.5, 7.5))
             .line((1.5, 12.5), (4, 7.5), (15, 7.5), (12.5, 12.5), close=True)),
    0xE8F4: ("FolderAdd", d().line((8, 12.5), (1.5, 12.5), (1.5, 3.5), (6, 3.5), (7.5, 5), (14.5, 5), (14.5, 7.5))
             .line((12.5, 9), (12.5, 15)).line((9.5, 12), (15.5, 12))),
    0xE7C3: ("Page", sheet()),
    0xE8A5: ("Document", sheet()),
    0xE943: ("Code", braces()),
    0xE756: ("Program", d().box(1.5, 2.5, 14.5, 13.5).line((4.2, 5.8), (6.6, 8), (4.2, 10.2)).line((8.2, 10.5), (11.5, 10.5))),
    0xE91B: ("Picture", d().box(1, 1, 15, 15, r=2.2).ring(10.8, 5.2, 1.2).line((1.9, 14), (7.1, 8.8), (8.9, 8.8), (14.1, 14))),
    0xE8D6: ("Media", d().ring(4.3, 12, 2).line((6.3, 12), (6.3, 3.5), (13.3, 2), (13.3, 10.5)).ring(11.3, 10.5, 2)),
    0xE714: ("Video", d().box(1.5, 4, 10.5, 12).line((10.5, 7.2), (14.5, 4.7), (14.5, 11.3), (10.5, 8.8))),
    0xF012: ("Archive", zipped()),
    0xE7B8: ("Parcel", d().line((8, 0.9), (14.8, 3.9), (14.8, 12.1), (8, 15.1), (1.2, 12.1), (1.2, 3.9), close=True).line((1.2, 3.9), (8, 6.9), (14.8, 3.9)).line((8, 6.9), (8, 15.1))),  # stands in for Archive
    0xE74D: ("Delete", d().line((1, 3.4), (15, 3.4)).line((5.6, 3.4), (5.6, 1.6), (6.4, 0.7), (9.6, 0.7), (10.4, 1.6), (10.4, 3.4))
             .line((2.7, 3.4), (3.7, 14.4), (4.6, 15.3), (11.4, 15.3), (12.3, 14.4), (13.3, 3.4)).line((6.5, 6.5), (6.5, 12.2)).line((9.5, 6.5), (9.5, 12.2))),
    0xE70F: ("Edit", d().line((1.4, 14.6), (2.4, 10.8), (11.4, 1.8), (12.4, 1.4), (14.6, 3.6), (14.2, 4.6), (5.2, 13.6), close=True).line((9.9, 3.3), (12.7, 6.1))),
    0xE72A: ("Forward", d().line((0.6, 8), (15.3, 8)).line((8.6, 1.3), (15.3, 8), (8.6, 14.7))),
    0xE73E: ("Check", d().line((1.7, 8.6), (5.6, 12.5), (14.6, 3.5))),
    0xE946: ("Info", d().ring(8, 8, 7.2).line((8, 7.4), (8, 11.4)).disc(8, 4.9, 0.85)),
    0xE896: ("Extract", d().line((8, 0.6), (8, 12)).line((3.3, 7.3), (8, 12), (12.7, 7.3)).line((2.5, 15), (13.5, 15))),
    0xE8E5: ("OpenFile", d().line((3.5, 6.2), (3.5, 2.5), (4.5, 1.5), (9.3, 1.5), (13.5, 5.7), (13.5, 13.5), (12.5, 14.5), (9.2, 14.5))
             .line((9.3, 1.5), (9.3, 5.7), (13.5, 5.7)).disc(4.4, 11.4, 4.1)
             .shape([(3.1, 9.4), (6.4, 9.4), (6.4, 12.7), (5.4, 12.7), (5.4, 11.1), (3.2, 13.3), (2.5, 12.6), (4.7, 10.4), (3.1, 10.4)], hole=True)),
    0xE721: ("Search", d().ring(6.4, 6.4, 5).line((10, 10), (15, 15))),
    0xE894: ("Clear", cross(3.6)),
    0xE70D: ("ChevronDown", d().line((2.5, 5.3), (8, 10.8), (13.5, 5.3))),
    0xE70E: ("ChevronUp", d().line((2.5, 10.8), (8, 5.3), (13.5, 10.8))),
    0xE76C: ("ChevronRight", d().line((5.3, 2.5), (10.8, 8), (5.3, 13.5))),
    0xE7B3: ("Eye", eye()),
    0xED1A: ("EyeOff", eye().line((2.5, 2.5), (13.5, 13.5))),
    0xE72E: ("Lock", d().box(3, 7, 13, 14.5).line((5, 7), (5, 5)).arc(8, 5, 3, 180, 360).line((11, 5), (11, 7)).disc(8, 10.8, 1)),
    0xE7BA: ("Warning", d().line((8, 1.8), (15, 14), (1, 14), close=True).line((8, 6.3), (8, 9.8)).disc(8, 11.9, 0.8)),
    # filled ones have their sign cut out
    0xEA39: ("Error", badge().shape([(5, 5.9), (5.9, 5), (8, 7.1), (10.1, 5), (11, 5.9), (8.9, 8), (11, 10.1), (10.1, 11), (8, 8.9), (5.9, 11), (5, 10.1), (7.1, 8)], hole=True)),
    0xE930: ("Success", d().ring(8, 8, 7.2).line((4.9, 8.3), (7.1, 10.5), (11.2, 5.9))),
    0xE72C: ("Refresh", d().arc(8, 8, 5.8, -40, 270).line((8, 2.2), (12.4, 4.3)).line((12.7, 0.9), (12.5, 4.3), (9.2, 4.5))),
    0xE8C8: ("Copy", d().box(5, 4.5, 13.5, 14.5).line((3, 11.5), (2.5, 11), (2.5, 2.5), (3.5, 1.5), (10, 1.5), (10.5, 2))),
    0xE8C6: ("Cut", d().ring(4, 12.2, 2).ring(12, 12.2, 2).line((5.1, 10.5), (11.5, 1.5)).line((10.9, 10.5), (4.5, 1.5))),
    0xE77F: ("Paste", d().box(2.5, 2.8, 13.5, 14.5).box(5.5, 1.3, 10.5, 4.3, r=0.7)),
    0xE7A7: ("Undo", d().line((6, 2), (2.2, 5.8), (6, 9.6)).line((2.2, 5.8), (9.5, 5.8)).arc(9.5, 9.8, 4, -90, 90).line((9.5, 13.8), (6, 13.8))),
    0xE712: ("More", d().disc(3, 8, 1.2).disc(8, 8, 1.2).disc(13, 8, 1.2)),
    0xEC4A: ("Speed", d().arc(8, 9.5, 6.3, 155, 385).line((8, 9.5), (11.2, 5.6)).disc(8, 9.5, 1.2)),
    0xE71B: ("Link", d().arc(4.9, 8, 3.4, 60, 300).line((6.6, 5.06), (7.2, 5.5)).line((6.6, 10.94), (7.2, 10.5))
             .arc(11.1, 8, 3.4, -120, 120).line((9.4, 5.06), (8.8, 5.5)).line((9.4, 10.94), (8.8, 10.5)).line((5.2, 8), (10.8, 8))),
    0xE81C: ("History", d().arc(8, 8, 7.1, -152, 170).line((1.4, 1.2), (1.4, 4.8), (5, 4.8)).line((7.6, 3.8), (7.6, 8.4), (10.8, 8.4))),
}


def glyph(drawing):
    pen = TTGlyphPen(None)
    for shape in drawing.shapes:
        for i, (x, y) in enumerate(shape):
            # The box the app gives an icon goes from the ascent down to the descent, here the whole em.
            (pen.lineTo if i else pen.moveTo)((round(x * UNIT), round(EM - y * UNIT)))
        pen.closePath()
    return pen.glyph()


def main():
    names = {code: name for code, (name, _) in ICONS.items()}
    order = [".notdef", *names.values()]
    font = FontBuilder(EM, isTTF=True)
    font.setupGlyphOrder(order)
    font.setupCharacterMap(names)
    font.setupGlyf({".notdef": TTGlyphPen(None).glyph(), **{name: glyph(drawing) for name, drawing in ICONS.values()}})
    # Whoever draws them moves every glyph so far that it begins where this says.
    font.setupHorizontalMetrics({name: (EM, getattr(font.font["glyf"][name], "xMin", 0)) for name in order})
    font.setupHorizontalHeader(ascent=EM, descent=0)
    font.setupNameTable({"familyName": "Furl Icons", "styleName": "Regular", "uniqueFontIdentifier": "Furl Icons",
                         "fullName": "Furl Icons", "psName": "FurlIcons", "version": "Version 1.0"})
    font.setupOS2(sTypoAscender=EM, sTypoDescender=0, usWinAscent=EM, usWinDescent=0, fsSelection=0x40)
    font.setupPost()
    font.save(sys.argv[1] if len(sys.argv) > 1 else "linux/furl-icons.ttf")


main()
