#!/usr/bin/env python3
"""Generate the original YVANO dock icons (96x96 RGBA, straight alpha).

Run from the repository root: python3 scripts/generate-icons.py  (needs Pillow)
"""
from pathlib import Path
from PIL import Image, ImageChops, ImageDraw, ImageFilter

SIZE, SS = 96, 8
W = SIZE * SS
OUT = Path("kernel/assets/icons")


def s(v):
    return int(round(v * SS))


def box(*v):
    return [s(c) for c in v]


def gradient(top, bottom, y0=0, y1=96):
    strip = Image.new("RGBA", (1, W))
    for y in range(W):
        t = min(1.0, max(0.0, (y / SS - y0) / (y1 - y0)))
        strip.putpixel((0, y), tuple(round(a + (b - a) * t) for a, b in zip(top, bottom)) + (255,))
    return strip.resize((W, W))


def mask(draw_fn):
    m = Image.new("L", (W, W), 0)
    draw_fn(ImageDraw.Draw(m))
    return m


def paint(img, m, fill, opacity=255):
    layer = fill.copy() if isinstance(fill, Image.Image) else Image.new("RGBA", (W, W), fill + (255,))
    layer.putalpha(ImageChops.multiply(layer.getchannel("A"), m.point(lambda v: v * opacity // 255)))
    img.alpha_composite(layer)


def shadow(img, m, dy=2.5, blur=2.2, opacity=110):
    soft = ImageChops.offset(m, 0, s(dy)).filter(ImageFilter.GaussianBlur(s(blur)))
    paint(img, soft, (0, 0, 0), opacity)


def tile(top, bottom):
    """Shared family silhouette: soft shadow, gradient squircle, top light."""
    img = Image.new("RGBA", (W, W), (0, 0, 0, 0))
    body = mask(lambda d: d.rounded_rectangle(box(5, 3, 91, 89), s(23), fill=255))
    shadow(img, body)
    paint(img, body, gradient(top, bottom, 3, 89))
    inner = mask(lambda d: d.rounded_rectangle(box(5, 4.6, 91, 90.6), s(23), fill=255))
    paint(img, ImageChops.subtract(body, inner), (255, 255, 255), 95)
    return img


def glyph(img, draw_fn, fill=(255, 255, 255), lift=True, opacity=255):
    m = mask(draw_fn)
    if lift:
        shadow(img, m, 1.8, 1.4, 70)
    paint(img, m, fill, opacity)


def files():
    img = tile((57, 196, 190), (24, 104, 140))
    glyph(img, lambda d: d.rounded_rectangle(box(20, 24, 48, 44), s(6), fill=255), (13, 72, 100), False)
    glyph(img, lambda d: d.rounded_rectangle(box(20, 31, 76, 68), s(7), fill=255), (13, 72, 100), False)
    glyph(img, lambda d: d.rounded_rectangle(box(27, 26, 69, 60), s(4), fill=255), (240, 250, 252))
    for y, x in ((33, 58), (39, 50)):
        glyph(img, lambda d, y=y, x=x: d.rounded_rectangle(box(33, y, x, y + 2.8), s(1.4), fill=255), (126, 176, 190), False)
    glyph(img, lambda d: d.rounded_rectangle(box(18, 43, 78, 72), s(8), fill=255), gradient((255, 214, 120), (243, 160, 62), 43, 72))
    glyph(img, lambda d: d.rounded_rectangle(box(40, 52, 56, 57), s(2.5), fill=255), (150, 91, 24), False)
    return img


def system_info():
    img = tile((142, 122, 240), (70, 52, 158))
    glyph(img, lambda d: d.arc(box(20, 18, 76, 74), 140, 400, fill=255, width=s(6)), lift=False, opacity=70)
    glyph(img, lambda d: d.arc(box(20, 18, 76, 74), 140, 332, fill=255, width=s(6)), (128, 240, 222))
    pts = [(27, 48), (38, 48), (43, 36), (51, 60), (56, 48), (69, 48)]

    def pulse(d):
        d.line([(s(x), s(y)) for x, y in pts], fill=255, width=s(4.6), joint="curve")
        for x, y in (pts[0], pts[-1]):
            d.ellipse(box(x - 2.3, y - 2.3, x + 2.3, y + 2.3), fill=255)

    glyph(img, pulse)
    return img


def settings():
    img = tile((136, 150, 172), (61, 71, 92))
    for y, knob, color in ((28, 60, (255, 190, 92)), (46, 34, (106, 222, 207)), (64, 53, (172, 158, 255))):
        glyph(img, lambda d, y=y: d.rounded_rectangle(box(21, y - 2.6, 75, y + 2.6), s(2.6), fill=255), (32, 40, 58), False)
        glyph(img, lambda d, y=y, k=knob: d.rounded_rectangle(box(21, y - 2.6, k, y + 2.6), s(2.6), fill=255), color, False)
        glyph(img, lambda d, y=y, k=knob: d.ellipse(box(k - 8, y - 8, k + 8, y + 8), fill=255))
        glyph(img, lambda d, y=y, k=knob: d.ellipse(box(k - 3, y - 3, k + 3, y + 3), fill=255), color, False)
    return img


def terminal():
    img = tile((52, 61, 82), (12, 15, 25))
    glyph(img, lambda d: d.rounded_rectangle(box(14, 13, 82, 22), s(4.5), fill=255), lift=False, opacity=24)
    for x, color in ((19, (255, 122, 122)), (27, (255, 204, 102)), (35, (106, 222, 150))):
        glyph(img, lambda d, x=x: d.ellipse(box(x - 2, 15.5, x + 2, 19.5), fill=255), color, False)

    def chevron(d):
        pts = [(24, 37), (40, 50), (24, 63)]
        d.line([(s(x), s(y)) for x, y in pts], fill=255, width=s(7), joint="curve")
        for x, y in (pts[0], pts[-1]):
            d.ellipse(box(x - 3.5, y - 3.5, x + 3.5, y + 3.5), fill=255)

    glyph(img, chevron, gradient((122, 244, 220), (74, 168, 255), 34, 66))
    glyph(img, lambda d: d.rounded_rectangle(box(48, 60, 72, 67), s(3.5), fill=255), (244, 247, 255))
    return img


def yvano(active):
    """The brand mark: a round orb (apps are squircles) with two wings, a stem and a spark."""
    img = Image.new("RGBA", (W, W), (0, 0, 0, 0))
    orb = mask(lambda d: d.ellipse(box(3, 2, 93, 92), fill=255))
    shadow(img, orb)
    # Aurora rim: cyan -> violet -> coral, unique to the Start mark.
    rim = gradient((92, 236, 255), (140, 92, 246), 2, 60)
    rim.alpha_composite(Image.composite(gradient((140, 92, 246), (255, 126, 148), 56, 92), rim,
                                        mask(lambda d: d.rectangle(box(0, 58, 96, 96), fill=255))))
    paint(img, orb, rim)
    core = mask(lambda d: d.ellipse(box(7.5, 6.5, 88.5, 87.5), fill=255))
    if active:
        paint(img, core, gradient((76, 72, 168), (44, 30, 104), 6, 88))
    else:
        paint(img, core, gradient((36, 43, 82), (13, 15, 34), 6, 88))

    def poly(points):
        return lambda d: d.polygon([(s(x), s(y)) for x, y in points], fill=255)

    glyph(img, poly([(20, 25), (34, 25), (51, 49), (45, 58), (39, 55)]), gradient((130, 244, 255), (66, 150, 255), 25, 58))
    glyph(img, poly([(76, 25), (62, 25), (41, 58), (41, 74), (55, 68), (55, 58)]), gradient((255, 255, 255), (190, 170, 255), 25, 74))
    glyph(img, poly([(48, 17), (53.5, 25), (48, 33), (42.5, 25)]), (255, 150, 160))
    return img


OUT.mkdir(parents=True, exist_ok=True)
icons = {"files": files(), "system": system_info(), "settings": settings(), "terminal": terminal(),
         "start": yvano(False), "start_active": yvano(True)}
for name, image in icons.items():
    (OUT / f"{name}.rgba").write_bytes(image.resize((SIZE, SIZE), Image.LANCZOS).tobytes())
