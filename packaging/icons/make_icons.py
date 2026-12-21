"""Generate the XM-rs Solitaire icon set. Needs Pillow: python make_icons.py
Writes icon-<N>.png (16..1024), xmsol.ico, and the PNGs used by packaging."""
import math, os
from PIL import Image, ImageDraw

S = 1024
HERE = os.path.dirname(os.path.abspath(__file__))

def heart(d, cx, cy, r, col):
    pts = []
    for i in range(361):
        t = math.radians(i)
        x = 16 * math.sin(t) ** 3
        y = -(13 * math.cos(t) - 5 * math.cos(2 * t) - 2 * math.cos(3 * t) - math.cos(4 * t))
        pts.append((cx + x * r / 17, cy + y * r / 17))
    d.polygon(pts, fill=col)

def spade(d, cx, cy, r, col):
    pts = []
    for i in range(361):
        t = math.radians(i)
        x = 16 * math.sin(t) ** 3
        y = (13 * math.cos(t) - 5 * math.cos(2 * t) - 2 * math.cos(3 * t) - math.cos(4 * t))
        pts.append((cx + x * r / 17, cy + y * r / 17))
    d.polygon(pts, fill=col)
    d.polygon([(cx, cy), (cx - r * .38, cy + r * 1.15), (cx + r * .38, cy + r * 1.15)], fill=col)

def card(angle, suit):
    w, h = 520, 720
    im = Image.new("RGBA", (w + 8, h + 8), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    d.rounded_rectangle((4, 4, w + 4, h + 4), 56, fill=(250, 250, 245, 255), outline=(40, 40, 40, 255), width=10)
    col = (200, 30, 40, 255) if suit == "h" else (25, 25, 30, 255)
    (heart if suit == "h" else spade)(d, w / 2 + 4, h / 2 + 4 - (0 if suit == "h" else 40), 190, col)
    return im.rotate(angle, resample=Image.BICUBIC, expand=True)

img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
d = ImageDraw.Draw(img)
d.rounded_rectangle((16, 16, S - 16, S - 16), 190, fill=(20, 110, 60, 255))
d.rounded_rectangle((16, 16, S - 16, S - 16), 190, outline=(10, 70, 40, 255), width=14)
for angle, suit, pos in ((14, "s", (80, 110)), (-12, "h", (360, 190))):
    c = card(angle, suit)
    sh = Image.new("RGBA", c.size, (0, 0, 0, 0))
    sh.putalpha(c.getchannel("A").point(lambda a: a // 3))
    img.alpha_composite(sh, (pos[0] + 14, pos[1] + 18))
    img.alpha_composite(c, pos)
img.save(os.path.join(HERE, "source-1024.png"))

sizes = [16, 24, 32, 48, 64, 128, 256, 512, 1024]
for n in sizes:
    img.resize((n, n), Image.LANCZOS).save(os.path.join(HERE, f"icon-{n}.png"))
# 16@2x etc for macOS iconset are produced by build-app.sh from these.
img.save(os.path.join(HERE, "xmsol.ico"), sizes=[(n, n) for n in (16, 24, 32, 48, 64, 128, 256)])
print("ok")

# MSIX logo assets
win = os.path.join(HERE, "..", "windows", "Images")
os.makedirs(win, exist_ok=True)
for name, n in (("Square44x44Logo.png", 44), ("Square150x150Logo.png", 150), ("StoreLogo.png", 50)):
    img.resize((n, n), Image.LANCZOS).save(os.path.join(win, name))
for n in (16, 24, 32, 48, 256):
    img.resize((n, n), Image.LANCZOS).save(os.path.join(win, f"Square44x44Logo.targetsize-{n}.png"))
    img.resize((n, n), Image.LANCZOS).save(os.path.join(win, f"Square44x44Logo.altform-unplated_targetsize-{n}.png"))
