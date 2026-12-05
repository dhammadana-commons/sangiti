#!/usr/bin/env python3
"""Rebuild the Dhammadāna brand kit from brand/source/dhammadana_logo.jpg.

Steps: upscale 4x, split pixels into navy / gold / paper by colour,
trace each colour with potrace, then write the SVG variants and PNG
exports.  Needs: python3, numpy, pillow, cairosvg, potrace (CLI).
Usage: python3 tools/build_brand.py <brand-dir>
"""
import json, re, subprocess, sys, tempfile, pathlib
import numpy as np
from PIL import Image, ImageFilter
import cairosvg

OUT = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else "brand")
SRC = OUT / "source" / "dhammadana_logo.jpg"
P = json.loads((OUT / "palette.json").read_text())
NAVY, GOLD, PAPER = (P["brand"][k] for k in ("navy", "gold", "paper"))
SC = 4

def rgb(h): return [int(h[i:i + 2], 16) for i in (1, 3, 5)]

def trace():
    im = Image.open(SRC).convert("RGB")
    W, H = im.width * SC, im.height * SC
    a = np.asarray(im.resize((W, H), Image.LANCZOS).filter(ImageFilter.GaussianBlur(2))).astype(float)
    C = np.array([rgb(NAVY), rgb(GOLD), rgb(PAPER)], float)
    near = (((a[:, :, None, :] - C[None, None]) ** 2).sum(-1)).argmin(-1)
    rb, L = a[:, :, 0] - a[:, :, 2], a.mean(-1)
    # Gold: nearest to gold and warm (drops the navy/paper anti-alias fringe).
    gold = (near == 1) & (rb > 25)
    navy = ~gold & (L < 137)
    out = {}
    with tempfile.TemporaryDirectory() as td:
        for name, m in (("navy", navy), ("gold", gold)):
            pbm, svg = f"{td}/{name}.pbm", f"{td}/{name}.svg"
            Image.fromarray(np.where(m, 0, 255).astype(np.uint8)).save(pbm)
            subprocess.run(["potrace", "-s", "-t", "60", "-a", "1.0", "-O", "0.4", "--flat", "-o", svg, pbm], check=True)
            s = open(svg).read()
            g = re.search(r'<g transform="([^"]*)"[^>]*>(.*?)</g>', s, re.S)
            d = " ".join(re.findall(r'd="([^"]*)"', g.group(2)))
            ys, xs = np.where(m)
            out[name] = dict(d=" ".join(d.split()), bbox=(xs.min(), ys.min(), xs.max(), ys.max()))
        out["tf"] = g.group(1)
    return out, H

T, H = trace()
TF = f'translate(0 {H}) scale(0.1 -0.1)'

def svg(view, parts, bg=None, size=None, rx=0):
    x, y, w, h = view
    attrs = f' width="{size}" height="{size}"' if size else ""
    body = f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{rx}" fill="{bg}"/>' if bg else ""
    for name, fill in parts:
        body += f'<path class="{name}" fill="{fill}" transform="{TF}" d="{T[name]["d"]}"/>'
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{x} {y} {w} {h}"{attrs} role="img" aria-label="Dhammadāna">'
            f'<title>Dhammadāna</title>{body}</svg>\n')

def box(names, pad):
    b = np.array([T[n]["bbox"] for n in names])
    x0, y0, x1, y1 = b[:, 0].min() - pad, b[:, 1].min() - pad, b[:, 2].max() + pad, b[:, 3].max() + pad
    return (int(x0), int(y0), int(x1 - x0), int(y1 - y0))

def square(names, frac):
    """Square view with the art filling `frac` of the side, centred."""
    x, y, w, h = box(names, 0)
    s = max(w, h) / frac
    return (int(x + w / 2 - s / 2), int(y + h / 2 - s / 2), int(s), int(s))

def write(path, text):
    p = OUT / path; p.parent.mkdir(parents=True, exist_ok=True); p.write_text(text)

def png(path, svgtext, px, bg=None):
    p = OUT / path; p.parent.mkdir(parents=True, exist_ok=True)
    cairosvg.svg2png(bytestring=svgtext.encode(), write_to=str(p), output_width=px, output_height=px if 'square' else None, background_color=bg)

FULL = box(["navy", "gold"], 40)
logo = svg(FULL, [("navy", NAVY), ("gold", GOLD)])
write("logo/dhammadana-logo.svg", logo)
write("logo/dhammadana-logo-reverse.svg", svg(FULL, [("navy", PAPER), ("gold", GOLD)]))
write("logo/dhammadana-logo-mono.svg", svg(FULL, [("navy", "currentColor"), ("gold", "currentColor")]))
WHEEL = box(["gold"], 20)
write("logo/dhammacakka.svg", svg(WHEEL, [("gold", GOLD)]))
write("logo/dhammacakka-mono.svg", svg(WHEEL, [("gold", "currentColor")]))
for w in (512, 1024, 2048):
    cairosvg.svg2png(bytestring=logo.encode(), write_to=str(OUT / f"logo/dhammadana-logo-{w}.png"), output_width=w)

# App icon: the full logo on paper. Small sizes (< 64 px) use the wheel on navy,
# because the hand and book lines vanish below that.
ICON_FULL = square(["navy", "gold"], 0.80)
x, y, s, _ = ICON_FULL
icon_full = svg(ICON_FULL, [("navy", NAVY), ("gold", GOLD)], bg=PAPER, rx=0)
ICON_SMALL = square(["gold"], 0.78)
icon_small = svg(ICON_SMALL, [("gold", GOLD)], bg=NAVY, rx=ICON_SMALL[2] * 0.2)
icon_small_sq = svg(ICON_SMALL, [("gold", GOLD)], bg=NAVY)  # iOS masks corners itself
write("icons/app-icon.svg", icon_full)
write("icons/app-icon-small.svg", icon_small)
write("icons/favicon.svg", icon_small)
def r(svgt, px, path):
    p = OUT / path; p.parent.mkdir(parents=True, exist_ok=True)
    cairosvg.svg2png(bytestring=svgt.encode(), write_to=str(p), output_width=px, output_height=px)
for px in (16, 32, 48):
    r(icon_small, px, f"icons/favicon-{px}.png")
r(icon_full, 180, "icons/apple-touch-icon.png")
for px in (192, 512, 1024):
    r(icon_full, px, f"icons/icon-{px}.png")
# Android adaptive icon: 108dp canvas, art inside the 66dp safe circle.
ADAPT = square(["navy", "gold"], 0.50)
fg = svg(ADAPT, [("navy", NAVY), ("gold", GOLD)])
write("icons/android/ic_launcher_foreground.svg", fg)
for dens, dp in (("mdpi", 1), ("hdpi", 1.5), ("xhdpi", 2), ("xxhdpi", 3), ("xxxhdpi", 4)):
    r(fg, int(108 * dp), f"icons/android/mipmap-{dens}/ic_launcher_foreground.png")
    r(icon_full, int(48 * dp), f"icons/android/mipmap-{dens}/ic_launcher.png")
# iOS (for later): App Store 1024 + the standard point sizes; no transparency.
for pt, scales in ((20, (1, 2, 3)), (29, (1, 2, 3)), (40, (1, 2, 3)), (60, (2, 3)), (76, (1, 2)), (83.5, (2,))):
    for sc in scales:
        px = int(round(pt * sc)); name = f"AppIcon-{pt:g}x{pt:g}@{sc}x.png"
        r(icon_full if px >= 64 else icon_small_sq, px, f"icons/ios/{name}")
r(icon_full, 1024, "icons/ios/AppIcon-1024.png")
# GitHub org avatar: square, wheel-and-book on paper.
r(icon_full, 500, "icons/github-org-avatar.png")
print("ok", FULL, WHEEL)
