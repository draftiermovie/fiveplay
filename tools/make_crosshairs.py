"""Draws the crosshairs in assets/ui/crosshairs: white shapes with a dark
outline, so they show on any background.

    python tools/make_crosshairs.py

Needs Pillow (pip install pillow). `standard.png` is drawn too: the design's
four plain bars, without an outline."""
import math
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter

OUT = Path(__file__).resolve().parent.parent / "assets" / "ui" / "crosshairs"
SIZE, FINE = 72, 8  # pixels, and how much larger they are drawn
MID = SIZE / 2


class Mark:
    """A shape in pixels from the centre, drawn large and scaled down."""

    def __init__(self):
        self.mask = Image.new("L", (SIZE * FINE, SIZE * FINE), 0)
        self.draw = ImageDraw.Draw(self.mask)

    def at(self, x, y):
        return ((MID + x) * FINE, (MID + y) * FINE)

    def poly(self, points):
        self.draw.polygon([self.at(*p) for p in points], fill=255)

    def around(self, points, count=4, start=0):
        """The same polygon turned `count` times about the centre."""
        for i in range(count):
            a = math.radians(start + 360 * i / count)
            c, s = math.cos(a), math.sin(a)
            self.poly([(x * c - y * s, x * s + y * c) for x, y in points])

    def bars(self, near, far, width, count=4, start=0, tip=None):
        """Bars pointing at the centre, narrowing to `tip` there."""
        tip = width if tip is None else tip
        self.around([(near, -tip / 2), (far, -width / 2), (far, width / 2), (near, tip / 2)], count, start)

    def dot(self, r):
        self.draw.ellipse([self.at(-r, -r), self.at(r, r)], fill=255)

    def ring(self, r, width, gaps=0, gap=0, start=0):
        """A ring, broken by `gaps` openings of `gap` degrees."""
        box = [self.at(-r - width / 2, -r - width / 2), self.at(r + width / 2, r + width / 2)]
        if not gaps:
            self.draw.arc(box, 0, 360, fill=255, width=round(width * FINE))
        for i in range(gaps):
            a = start + 360 * i / gaps
            self.draw.arc(box, a + gap / 2, a + 360 / gaps - gap / 2, fill=255, width=round(width * FINE))

    def save(self, name, outline=1.6):
        shape = self.mask
        edge = shape.filter(ImageFilter.GaussianBlur(outline * FINE * 0.5)).point(lambda v: 255 if v > 8 else 0) if outline else shape
        alpha = ImageChops.lighter(shape, edge.point(lambda v: v * 200 // 255))
        white = shape.resize((SIZE, SIZE), Image.LANCZOS)
        alpha = alpha.resize((SIZE, SIZE), Image.LANCZOS)
        ink = Image.new("RGB", (SIZE, SIZE), (10, 12, 18))
        ink.paste((255, 255, 255), mask=white)
        if not outline:
            ink = Image.new("RGB", (SIZE, SIZE), (255, 255, 255))
        ink.putalpha(alpha)
        ink.save(OUT / f"{name}.png", optimize=True)


m = Mark()  # Four needles, sharp towards the centre.
m.bars(8, 27, 4.4, tip=1.8)
m.save("cross")

m = Mark()
m.bars(11, 28, 3.6)
m.dot(2.4)
m.save("cross_dot")

m = Mark()  # A ring opened at the four quarters.
m.ring(24, 3, gaps=4, gap=26, start=0)
m.dot(2.6)
m.save("circle_dot")

m = Mark()  # Two rings and long hairs.
m.ring(12, 2.6)
m.ring(25, 2.6, gaps=4, gap=40, start=0)
m.bars(17, 33, 2.8)
m.dot(1.8)
m.save("target")

m = Mark()  # Four corners.
m.around([(-26, -26), (-12, -26), (-12, -22.6), (-22.6, -22.6), (-22.6, -12), (-26, -12)])
m.dot(2.4)
m.save("brackets")

m = Mark()  # Arrowheads closing in.
m.around([(9, 0), (20, -9), (20, -4.6), (14.4, 0), (20, 4.6), (20, 9)])
m.save("chevrons")

m = Mark()  # A triangle of bars in a broken ring.
m.ring(19, 3, gaps=3, gap=46, start=-90)
m.bars(9, 26, 3.4, count=3, start=-90, tip=2)
m.dot(1.8)
m.save("reticle")

m = Mark()
m.dot(3.4)
m.save("dot")

m = Mark()
m.bars(14, 36, 4)
m.save("standard", outline=0)
