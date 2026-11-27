"""Writes the plugin's icons into first-gear-maker/icons.

SolidCraft only accepts its own icon subset for plugin icons (doc/02-manifest-and-dialog.md):
viewBox 0 0 64 64, absolute M L C Q A Z paths and circles, colours from the icon palette or
currentColor, strokes with a width and round joins and caps.

    python tools/make_icons.py
"""
import math
import os

INK = "#34465b"      # outlines
FACE = "#b8c3cf"     # passive face
LIGHT = "#e2e8ef"    # lightest passive face
BLUE = "#328bd3"     # accent
GAP = "#ffffff"      # erases to transparency

OUT = os.path.join(os.path.dirname(__file__), "..", "first-gear-maker", "icons")


def f(v):
    return ("%.2f" % v).rstrip("0").rstrip(".")


def path(points, fill="none", stroke=INK, width=2.5, close=True):
    d = "M" + " L".join("%s %s" % (f(x), f(y)) for x, y in points) + (" Z" if close else "")
    paint = 'fill="%s"' % fill
    if stroke != "none":
        paint += ' stroke="%s" stroke-width="%s" stroke-linejoin="round" stroke-linecap="round"' % (stroke, f(width))
    return '<path d="%s" %s/>' % (d, paint)


def circle(cx, cy, r, fill="none", stroke=INK, width=2.5):
    paint = 'fill="%s"' % fill
    if stroke != "none":
        paint += ' stroke="%s" stroke-width="%s" stroke-linejoin="round" stroke-linecap="round"' % (stroke, f(width))
    return '<circle cx="%s" cy="%s" r="%s" %s/>' % (f(cx), f(cy), f(r), paint)


def gear(cx, cy, r_root, r_tip, teeth, turn=0.0):
    """A gear silhouette with trapezoidal teeth."""
    pts = []
    tau = 2 * math.pi / teeth
    for i in range(teeth):
        a = turn + i * tau
        for frac, r in ((-0.30, r_root), (-0.16, r_tip), (0.16, r_tip), (0.30, r_root)):
            pts.append((cx + r * math.cos(a + frac * tau), cy + r * math.sin(a + frac * tau)))
    return pts


def lines(segments, stroke=BLUE, width=2.5):
    return "".join(path(s, stroke=stroke, width=width, close=False) for s in segments)


def spur():
    return path(gear(32, 32, 19, 27, 10), fill=FACE) + circle(32, 32, 7, fill=GAP)


def side_view(stripes):
    body = [(12, 14), (52, 14), (52, 50), (12, 50)]
    return path(body, fill=FACE) + lines(stripes)


def helical():
    return side_view([[(12 + 8 * i, 50), (20 + 8 * i, 14)] for i in range(1, 4)] + [[(12, 50), (20, 14)], [(44, 50), (52, 14)]])


def herringbone():
    return side_view([[(12 + 8 * i, 50), (18 + 8 * i, 32), (12 + 8 * i, 14)] for i in range(1, 5)])


def internal():
    return circle(32, 32, 27, fill=FACE) + path(gear(32, 32, 14, 20, 10), fill=GAP)


def rack():
    pts = [(6, 52), (6, 38)]
    for i in range(4):
        x = 8 + 13 * i
        pts += [(x, 38), (x + 3, 26), (x + 7, 26), (x + 10, 38)]
    pts += [(58, 38), (58, 52)]
    return path(pts, fill=FACE)


def bevel():
    cone = [(10, 50), (54, 50), (42, 20), (22, 20)]
    ribs = [[(18 + 7 * i, 50), (25.6 + 3.2 * i, 20)] for i in range(1, 5)]
    return path(cone, fill=FACE) + lines(ribs) + path([(22, 20), (42, 20), (40, 12), (24, 12)], fill=LIGHT)


def worm():
    shaft = [(6, 27), (58, 27), (58, 37), (6, 37)]
    thread = [(14, 18), (50, 18), (50, 46), (14, 46)]
    turns = [[(16 + 8 * i, 46), (22 + 8 * i, 18)] for i in range(4)]
    return path(shaft, fill=LIGHT) + path(thread, fill=FACE) + lines(turns)


def worm_wheel():
    wheel = path(gear(32, 38, 15, 21, 10), fill=FACE) + circle(32, 38, 5, fill=GAP)
    worm_ = path([(8, 6), (56, 6), (56, 16), (8, 16)], fill=LIGHT) + lines([[(18 + 8 * i, 16), (22 + 8 * i, 6)] for i in range(4)])
    return wheel + worm_


def gears():
    return path(gear(24, 26, 13, 19, 9), fill=FACE) + circle(24, 26, 5, fill=GAP) + path(gear(46, 45, 8, 13, 7, 0.45), fill=BLUE) + circle(46, 45, 3, fill=GAP)


def center_distance():
    """Two meshing gears and a dimension line between their centres."""
    big = path(gear(20, 40, 12, 17, 9), fill=FACE) + circle(20, 40, 3, fill=GAP)
    small = path(gear(43, 40, 6, 10, 6, 0.5), fill=LIGHT) + circle(43, 40, 2, fill=GAP)
    dim = lines([[(20, 34), (20, 8)], [(43, 34), (43, 8)], [(20, 12), (43, 12)], [(24, 9), (20, 12), (24, 15)], [(39, 9), (43, 12), (39, 15)]])
    return big + small + dim


if __name__ == "__main__":
    os.makedirs(OUT, exist_ok=True)
    for name, draw in (("spur", spur), ("helical", helical), ("herringbone", herringbone), ("internal", internal), ("rack", rack),
                       ("bevel", bevel), ("worm", worm), ("worm_wheel", worm_wheel), ("gears", gears),
                       ("center_distance", center_distance)):
        svg = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">%s</svg>\n' % draw()
        with open(os.path.join(OUT, name + ".svg"), "w", encoding="ascii", newline="\n") as fh:
            fh.write(svg)
        print(name, len(svg), "bytes")
