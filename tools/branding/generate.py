#!/usr/bin/env python3
"""Generate the SephOS x HermiTech brand assets from os/branding/src and os/branding/fonts.

    pip install pillow cairosvg && python3 tools/branding/generate.py

Writes os/branding/generated/ (committed, so image builds need no Python imaging deps):
  plymouth/sephos/    animated boot splash (script plugin): raven, glow, wordmark, HUD, status
  grub/sephos/        GRUB theme: background, fonts are made at build time with grub-mkfont
  wallpaper/          desktop / greeter wallpapers
  preview/            static previews for docs

Palette and type follow HermiTech-web (assets/css/style.css): background #060910, text #e0e0ff,
neon cyan #00f0ff, magenta #ff2e9d, violet #7700ff; Orbitron headings, Rajdhani body,
Share Tech Mono for terminals. The raven outline is HermiTech-web's raven (body.svg, unclipped).
"""

import io
import math
import os
import random
import shutil

import cairosvg
from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
BR = os.path.join(ROOT, "os", "branding")
OUT = os.path.join(BR, "generated")
FONT = lambda name, size: ImageFont.truetype(os.path.join(BR, "fonts", name), size)  # noqa: E731

BG = (6, 9, 16)
BG2 = (18, 18, 30)
TEXT = (224, 224, 255)
CYAN = (0, 240, 255)
MAGENTA = (255, 46, 157)
VIOLET = (119, 0, 255)
DIM = (138, 138, 170)

random.seed(1337)  # deterministic output


def raven(width, stroke=CYAN):
    svg = open(os.path.join(BR, "src", "raven-full.svg")).read()
    if stroke != CYAN:
        svg = svg.replace("#00f0ff", "#%02x%02x%02x" % stroke)
    png = cairosvg.svg2png(bytestring=svg.encode(), output_width=width)
    return Image.open(io.BytesIO(png)).convert("RGBA")


def glow(img, radius, strength=2):
    """Neon bloom: blurred copies of the image stacked under it."""
    pad = radius * 3
    base = Image.new("RGBA", (img.width + 2 * pad, img.height + 2 * pad), (0, 0, 0, 0))
    base.alpha_composite(img, (pad, pad))
    blur = base.filter(ImageFilter.GaussianBlur(radius))
    out = Image.new("RGBA", base.size, (0, 0, 0, 0))
    for _ in range(strength):
        out.alpha_composite(blur)
    out.alpha_composite(base)
    return out


def text_img(s, font, fill, tracking=0, glow_r=0):
    tmp = ImageDraw.Draw(Image.new("RGBA", (1, 1)))
    widths = [tmp.textlength(ch, font=font) for ch in s]
    w = int(sum(widths) + tracking * (len(s) - 1)) + 4
    asc, desc = font.getmetrics()
    img = Image.new("RGBA", (w, asc + desc + 4), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    x = 2
    for ch, cw in zip(s, widths):
        d.text((x, 2), ch, font=font, fill=fill)
        x += cw + tracking
    return glow(img, glow_r) if glow_r else img


def backdrop(w, h, grid=48, raven_w=0, vignette=True):
    """Navy gradient, faint cyan grid, star dust, violet haze; optional raven watermark."""
    img = Image.new("RGBA", (w, h), BG + (255,))
    d = ImageDraw.Draw(img)
    for y in range(h):
        t = y / max(1, h - 1)
        c = tuple(int(BG[i] + (BG2[i] - BG[i]) * t) for i in range(3))
        d.line([(0, y), (w, y)], fill=c + (255,))
    haze = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    hd = ImageDraw.Draw(haze)
    hd.ellipse([int(w * 0.55), int(-h * 0.35), int(w * 1.35), int(h * 0.55)], fill=VIOLET + (70,))
    hd.ellipse([int(-w * 0.3), int(h * 0.6), int(w * 0.35), int(h * 1.4)], fill=MAGENTA + (28,))
    img.alpha_composite(haze.filter(ImageFilter.GaussianBlur(min(w, h) // 5)))
    gl = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    gd = ImageDraw.Draw(gl)
    for x in range(0, w, grid):
        gd.line([(x, 0), (x, h)], fill=CYAN + (14,))
    for y in range(0, h, grid):
        gd.line([(0, y), (w, y)], fill=CYAN + (14,))
    img.alpha_composite(gl)
    for _ in range(w * h // 9000):
        x, y = random.randrange(w), random.randrange(h)
        a = random.randint(40, 160)
        col = random.choice([CYAN, TEXT, TEXT, MAGENTA])
        d.point((x, y), fill=col + (a,))
    if raven_w:
        r = raven(raven_w)
        r.putalpha(r.getchannel("A").point(lambda a: a * 0.18))
        img.alpha_composite(r, (w - raven_w - w // 20, h - r.height - h // 14))
    if vignette:
        v = Image.new("L", (w, h), 0)
        ImageDraw.Draw(v).ellipse([-w // 4, -h // 4, w + w // 4, h + h // 4], fill=255)
        v = v.filter(ImageFilter.GaussianBlur(min(w, h) // 6))
        dark = Image.new("RGBA", (w, h), (0, 0, 0, 200))
        dark.putalpha(ImageChops.invert(v).point(lambda a: a * 0.8))
        img.alpha_composite(dark)
    return img


def corner_brackets(w, h, length=40, width=3, color=CYAN, inset=24):
    img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    for (x, y, dx, dy) in [(inset, inset, 1, 1), (w - inset, inset, -1, 1), (inset, h - inset, 1, -1), (w - inset, h - inset, -1, -1)]:
        d.line([(x, y), (x + dx * length, y)], fill=color + (220,), width=width)
        d.line([(x, y), (x, y + dy * length)], fill=color + (220,), width=width)
    return glow(img, 4, 1).crop((12, 12, 12 + w, 12 + h))


def save(img, *parts):
    p = os.path.join(OUT, *parts)
    os.makedirs(os.path.dirname(p), exist_ok=True)
    img.save(p, optimize=True)
    return p


# ------------------------------------------------------------------ Plymouth
def plymouth():
    d = "plymouth/sephos"
    # assets designed for a 1080-line screen; the script scales them to the real resolution
    save(backdrop(1920, 1080, grid=54), d, "background.png")
    rv = raven(440)
    save(glow(rv, 6, 2), d, "raven.png")
    halo = glow(raven(440, stroke=MAGENTA), 20, 3)
    halo.putalpha(halo.getchannel("A").point(lambda a: min(255, int(a * 0.9))))
    save(halo, d, "raven-glow.png")
    word = text_img("SEPHOS", FONT("Orbitron-Bold.ttf", 120), CYAN + (255,), tracking=26, glow_r=10)
    save(word, d, "wordmark.png")
    # chromatic-aberration copies for the glitch frames
    for name, col in (("wordmark-m.png", MAGENTA), ("wordmark-v.png", VIOLET)):
        save(text_img("SEPHOS", FONT("Orbitron-Bold.ttf", 120), col + (150,), tracking=26), d, name)
    save(text_img("HERMITECH HOLDINGS  ·  POWERED BY TULPA", FONT("Rajdhani-Medium.ttf", 34), TEXT + (210,), tracking=6), d, "tagline.png")
    statuses = [
        "POWERING ON",
        "MOUNTING SYSTEM IMAGE",
        "ARMING HARDWARE INTERLOCK",
        "LOADING TULPA RUNTIME",
        "SEALING SANDBOX",
        "SYSTEM READY",
    ]
    for i, s in enumerate(statuses):
        save(text_img("> " + s, FONT("ShareTechMono-Regular.ttf", 30), CYAN + (230,), tracking=3), d, f"status-{i}.png")
    save(text_img("> POWERING DOWN", FONT("ShareTechMono-Regular.ttf", 30), MAGENTA + (230,), tracking=3), d, "status-down.png")
    # progress bar: track, fill (cyan→magenta), head spark
    W, H = 720, 10
    track = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    ImageDraw.Draw(track).rounded_rectangle([0, 0, W - 1, H - 1], radius=5, outline=CYAN + (110,), width=1, fill=(18, 18, 30, 200))
    save(track, d, "bar-track.png")
    fill = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    fd = ImageDraw.Draw(fill)
    for x in range(W):
        t = x / (W - 1)
        c = tuple(int(CYAN[i] + (MAGENTA[i] - CYAN[i]) * t) for i in range(3))
        fd.line([(x, 1), (x, H - 2)], fill=c + (255,))
    save(fill, d, "bar-fill.png")
    spark = Image.new("RGBA", (24, 24), (0, 0, 0, 0))
    ImageDraw.Draw(spark).ellipse([8, 8, 15, 15], fill=(255, 255, 255, 255))
    save(glow(spark, 5, 3), d, "spark.png")
    # orbiting nodes, scanline, HUD corners
    for name, col in (("node-c.png", CYAN), ("node-m.png", MAGENTA)):
        n = Image.new("RGBA", (20, 20), (0, 0, 0, 0))
        ImageDraw.Draw(n).ellipse([6, 6, 13, 13], fill=col + (255,))
        save(glow(n, 4, 2), d, name)
    scan = Image.new("RGBA", (1920, 90), (0, 0, 0, 0))
    sd = ImageDraw.Draw(scan)
    for y in range(90):
        a = int(70 * math.exp(-((y - 45) / 14) ** 2))
        sd.line([(0, y), (1920, y)], fill=CYAN + (a,))
    save(scan, d, "scanline.png")
    save(corner_brackets(1920, 1080, length=70, width=3), d, "hud.png")
    ring = Image.new("RGBA", (640, 640), (0, 0, 0, 0))
    rd = ImageDraw.Draw(ring)
    rd.ellipse([20, 20, 619, 619], outline=CYAN + (60,), width=2)
    for k in range(0, 360, 6):
        a = math.radians(k)
        r1, r2 = 300, 310 if k % 30 else 322
        rd.line([(320 + r1 * math.cos(a), 320 + r1 * math.sin(a)), (320 + r2 * math.cos(a), 320 + r2 * math.sin(a))], fill=CYAN + (90 if k % 30 else 170,), width=2)
    save(glow(ring, 3, 1), d, "ring.png")
    # password prompt (unused unless the disk is encrypted)
    box = Image.new("RGBA", (620, 70), (0, 0, 0, 0))
    ImageDraw.Draw(box).rounded_rectangle([0, 0, 619, 69], radius=8, fill=(18, 18, 30, 230), outline=MAGENTA + (200,), width=2)
    save(box, d, "entry.png")
    bullet = Image.new("RGBA", (18, 18), (0, 0, 0, 0))
    ImageDraw.Draw(bullet).ellipse([3, 3, 14, 14], fill=CYAN + (255,))
    save(bullet, d, "bullet.png")
    shutil.copy(os.path.join(BR, "src", "sephos.script"), os.path.join(OUT, d, "sephos.script"))
    shutil.copy(os.path.join(BR, "src", "sephos.plymouth"), os.path.join(OUT, d, "sephos.plymouth"))
    return statuses


# ------------------------------------------------------------------ GRUB
def grub():
    d = "grub/sephos"
    w, h = 1280, 720
    bg = backdrop(w, h, grid=40, raven_w=360)
    bg.alpha_composite(corner_brackets(w, h, length=48, width=2, inset=18))
    word = text_img("SEPHOS", FONT("Orbitron-Bold.ttf", 64), CYAN + (255,), tracking=14, glow_r=7)
    bg.alpha_composite(word, ((w - word.width) // 2, 34))
    tag = text_img("HERMITECH HOLDINGS  ·  POWERED BY TULPA", FONT("Rajdhani-Medium.ttf", 22), TEXT + (200,), tracking=4)
    bg.alpha_composite(tag, ((w - tag.width) // 2, 34 + word.height - 18))
    save(bg.convert("RGB"), d, "background.png")
    # selected-item highlight, 9-slice style (GRUB pixmap boxes): one stretchable centre
    sel = Image.new("RGBA", (16, 16), (0, 240, 255, 46))
    save(sel, d, "select_c.png")
    for side in ("n", "s"):
        edge = Image.new("RGBA", (16, 2), CYAN + (255,))
        save(edge, d, f"select_{side}.png")
    for side in ("w", "e"):
        edge = Image.new("RGBA", (2, 16), CYAN + (255,))
        save(edge, d, f"select_{side}.png")
    for c in ("nw", "ne", "sw", "se"):
        save(Image.new("RGBA", (2, 2), CYAN + (255,)), d, f"select_{c}.png")
    # full-screen frame shown while GRUB loads the kernel and initrd (replaces the terminal box)
    ld = backdrop(w, h, grid=40, raven_w=360)
    ld.alpha_composite(corner_brackets(w, h, length=48, width=2, inset=18))
    ld.alpha_composite(word, ((w - word.width) // 2, 34))
    ld.alpha_composite(tag, ((w - tag.width) // 2, 34 + word.height - 18))
    st = text_img("> LOADING KERNEL", FONT("ShareTechMono-Regular.ttf", 24), CYAN + (230,), tracking=3, glow_r=3)
    ld.alpha_composite(st, ((w - st.width) // 2, int(h * 0.80)))
    bar = Image.new("RGBA", (420, 4), CYAN + (90,))
    ld.alpha_composite(bar, ((w - 420) // 2, int(h * 0.80) + st.height + 6))
    save(ld.convert("RGB"), d, "loading.png")
    # terminal box (kernel-loading messages): navy panel with a cyan frame
    # (full-screen and fully transparent: the loading frame above is what shows)
    save(Image.new("RGBA", (16, 16), (0, 0, 0, 0)), d, "term_c.png")
    for side, size in (("n", (16, 1)), ("s", (16, 1)), ("w", (1, 16)), ("e", (1, 16))):
        save(Image.new("RGBA", size, (0, 0, 0, 0)), d, f"term_{side}.png")
    for c in ("nw", "ne", "sw", "se"):
        save(Image.new("RGBA", (1, 1), (0, 0, 0, 0)), d, f"term_{c}.png")
    shutil.copy(os.path.join(BR, "src", "theme.txt"), os.path.join(OUT, d, "theme.txt"))


# ------------------------------------------------------------------ wallpaper + previews
def wallpaper():
    for (w, h) in ((1920, 1080), (2560, 1440)):
        bg = backdrop(w, h, grid=int(h / 20), raven_w=int(h * 0.62))
        word = text_img("SEPHOS", FONT("Orbitron-Bold.ttf", int(h * 0.06)), CYAN + (235,), tracking=int(h * 0.012), glow_r=8)
        bg.alpha_composite(word, (int(w * 0.06), int(h * 0.08)))
        tag = text_img("HERMITECH HOLDINGS", FONT("Rajdhani-Medium.ttf", int(h * 0.022)), TEXT + (170,), tracking=5)
        bg.alpha_composite(tag, (int(w * 0.06) + 6, int(h * 0.08) + word.height - 8))
        save(bg.convert("RGB"), "wallpaper", f"sephos-hermitech-{w}x{h}.png")


def preview(statuses):
    """A static frame of the splash at 50% progress, for docs."""
    d = os.path.join(OUT, "plymouth", "sephos")
    L = lambda n: Image.open(os.path.join(d, n)).convert("RGBA")  # noqa: E731
    W, H = 1920, 1080
    f = L("background.png")
    f.alpha_composite(L("hud.png"))
    ring = L("ring.png")
    cx, cy = W // 2, int(H * 0.37)
    f.alpha_composite(ring, (cx - ring.width // 2, cy - ring.height // 2))
    g = L("raven-glow.png")
    g.putalpha(g.getchannel("A").point(lambda a: int(a * 0.6)))
    f.alpha_composite(g, (cx - g.width // 2, cy - g.height // 2))
    r = L("raven.png")
    f.alpha_composite(r, (cx - r.width // 2, cy - r.height // 2))
    wm = L("wordmark.png")
    f.alpha_composite(wm, (cx - wm.width // 2, int(H * 0.715) - wm.height // 2))
    tg = L("tagline.png")
    f.alpha_composite(tg, (cx - tg.width // 2, int(H * 0.79)))
    tr, fl = L("bar-track.png"), L("bar-fill.png")
    bx, by = cx - tr.width // 2, int(H * 0.86)
    f.alpha_composite(tr, (bx, by))
    f.alpha_composite(fl.crop((0, 0, fl.width // 2, fl.height)), (bx, by))
    sp = L("spark.png")
    f.alpha_composite(sp, (bx + fl.width // 2 - sp.width // 2, by + 5 - sp.height // 2))
    st = L("status-3.png")
    f.alpha_composite(st, (cx - st.width // 2, by + 26))
    save(f.convert("RGB").resize((1280, 720), Image.LANCZOS), "preview", "plymouth-frame.png")


if __name__ == "__main__":
    if os.path.isdir(OUT):
        shutil.rmtree(OUT)
    s = plymouth()
    grub()
    wallpaper()
    preview(s)
    print("generated", OUT)
