"""Derive the Floating Garden sky layers from the painted backgrounds.

Reads  assets/themes/floating-garden/background.png and background-night.png
Writes assets/themes/floating-garden/sky-day.png, sky-night.png, sky-atlas.png

The painted backgrounds bake clouds, stars and two distant islands into one
image, so nothing in them can move. This script fits a smooth cubic sky to the
clear-sky pixels, unmixes each painted cloud from that sky, and packs the
cut-outs into one atlas: day art in the top half, the matching night art at
the same offset in the bottom half. The rectangles it prints are pasted into
src/themes/floating_garden/sky.rs.

Needs Python 3 with numpy, scipy and Pillow. Run from the repository root:
    python scripts/build-sky-assets.py
"""

from pathlib import Path

import numpy as np
from PIL import Image
from scipy import ndimage

ART = Path("assets/themes/floating-garden")
PLATE = (256, 144)
ATLAS_WIDTH = 2048
PAD = 2


def load(name):
    return np.array(Image.open(ART / name).convert("RGB")).astype(float)


day = load("background.png")
night = load("background-night.png")
H, W, _ = day.shape
yy, xx = np.mgrid[0:H, 0:W]


def features(x, y):
    x = x / W
    y = y / H
    return np.stack([np.ones_like(x), x, y, x * x, x * y, y * y, x**3, x * x * y, x * y * y, y**3], -1)


ALL = features(xx, yy)


def fit_sky(image, mask, passes=2, tolerance=10):
    model = np.zeros_like(image)
    for step in range(passes):
        used = mask if step == 0 else mask & (np.abs(image - model).sum(-1) < tolerance)
        f = features(xx[used], yy[used])
        for channel in range(3):
            coef, *_ = np.linalg.lstsq(f, image[..., channel][used], rcond=None)
            model[..., channel] = ALL @ coef
    return model


# Day sky: blue pixels outside the sun corner.
blue = (day[..., 2] - day[..., 0] > 45) & (yy < 880)
# The plate fit skips cloud fringes; the unmixing fit keeps them so cloud edges stay soft.
day_sky = fit_sky(day, blue & ~((xx < 520) & (yy < 420)))
cloud_sky = fit_sky(day, blue & ~((xx < 500) & (yy < 350)), passes=1)
alpha = np.clip((day[..., 0] - cloud_sky[..., 0]) / np.maximum(255 - cloud_sky[..., 0], 8), 0, 1)
alpha = np.where(alpha < 0.04, 0, alpha)
clouds_mask = ndimage.binary_dilation(alpha > 0.03, iterations=6)
night_sky = fit_sky(night, (yy < 880) & ~clouds_mask, passes=3, tolerance=12)


def save_plate(model, name):
    plate = Image.fromarray(np.clip(model, 0, 255).astype(np.uint8)).resize(PLATE, Image.LANCZOS)
    plate.save(ART / name)


save_plate(day_sky, "sky-day.png")
save_plate(night_sky, "sky-night.png")

# Unmix every painted cloud from its sky; the night colours share the day alpha.
safe = np.maximum(alpha[..., None], 1e-3)
day_colour = np.clip((day - cloud_sky * (1 - alpha[..., None])) / safe, 0, 255)
night_colour = np.clip((night - night_sky * (1 - alpha[..., None])) / np.maximum(alpha[..., None], 0.05), 0, 255)


def cutout(x, y, w, h):
    return alpha[y : y + h, x : x + w].copy(), day_colour[y : y + h, x : x + w], night_colour[y : y + h, x : x + w]


def round_right(a, px=110):
    # The painting frame cuts these banks; close them with a puffy cap instead of a straight fade.
    h, w = a.shape
    start = w - px
    rows = np.flatnonzero(a[:, start] > 0.05)
    top, bottom = rows.min(), rows.max()
    centre, half = (top + bottom) / 2, (bottom - top) / 2 + 1
    y = np.arange(h)
    dome = np.sqrt(np.clip(1 - ((y - centre) / half) ** 2, 0, 1))
    puffs = 0.7 + 0.3 * np.abs(np.sin((y - top) / (half * 0.5) * np.pi))
    reach = start + px * 0.9 * dome * puffs
    t = np.clip((reach[:, None] - np.arange(w)[None, :]) / 14, 0, 1)
    mask = t * t * (3 - 2 * t)
    mask[:, :start] = 1
    return a * mask


labels, _ = ndimage.label(ndimage.binary_dilation(alpha > 0.08, iterations=4))
boxes = {}
for index, region in enumerate(ndimage.find_objects(labels)):
    ys, xs = region
    boxes[(xs.start, ys.start)] = (index + 1, xs.stop - xs.start, ys.stop - ys.start)


def component(x, y):
    label, w, h = boxes[(x, y)]
    a, d, n = cutout(x, y, w, h)
    a *= labels[y : y + h, x : x + w] == label
    return a, d, n


items = {}
# Clouds keep their painted origin so the first frame matches the original art.
for name, (x, y), edge in [
    ("cloud-0", (832, 0), True),
    ("cloud-1", (1396, 240), False),
    ("cloud-2", (1051, 349), True),
    ("cloud-3", (479, 391), False),
    ("cloud-4", (399, 572), False),
]:
    a, d, n = component(x, y)
    if name == "cloud-2":
        # This bank carries the larger distant island; lift it out as its own layer.
        saturation = d.max(-1) - d.min(-1)
        island = (slice(0, 124), slice(316, 482))
        # Above row 76 the box holds only the island; below it the rock sits in the bank,
        # so split by pixel: saturated or dark rock goes to the island, the pale rest stays cloud.
        rock = np.zeros(a.shape, bool)
        rock[island] = a[island] > 0
        rock[76:124] &= (saturation[76:124] > 45) | (d[76:124].mean(-1) < 150)
        rock[island] = ndimage.binary_dilation(rock[island]) & (a[island] > 0)
        items["mini-b"] = ((a * rock)[island], d[island].copy(), None)
        # The bank drifts away from the island, so fill the rock it covered from the nearest cloud.
        a[0:76][rock[0:76]] = 0
        hole = rock.copy()
        hole[0:76] = False
        _, (iy, ix) = ndimage.distance_transform_edt(hole, return_indices=True)
        a, d, n = a[iy, ix], d[iy, ix], n[iy, ix]
        # Drop faint ghosts the rock edges left behind.
        a[island] *= a[island] > 0.2
    if edge:
        a = round_right(a)
    items[name] = (a, d, n)
a, d, _ = component(1541, 321)
items["mini-a"] = (a, d, None)
radius = np.hypot(xx, yy)
fade = np.clip((radius - 330) / 200, 0, 1)
sun_alpha = (1 - fade * fade * (3 - 2 * fade))[0:420, 0:560]
items["sun"] = (sun_alpha, day[0:420, 0:560], day[0:420, 0:560])


def night_tint(colour):
    # Distant islands have no painted night version; darken them like the moonlit clouds.
    return colour * 0.38 + np.array([16, 26, 80]) * 0.62


order = sorted(items, key=lambda k: -items[k][0].shape[0])
x = y = row = 0
placed = {}
for name in order:
    h, w = items[name][0].shape
    if x + w + PAD > ATLAS_WIDTH:
        x, y, row = 0, y + row + PAD, 0
    placed[name] = (x, y, w, h)
    x += w + PAD
    row = max(row, h)
half = y + row + PAD
atlas = np.zeros((half * 2, ATLAS_WIDTH, 4), np.uint8)
for name, (x, y, w, h) in placed.items():
    a, d, n = items[name]
    n = night_tint(d) if n is None else n
    for top, colour in ((y, d), (y + half, n)):
        atlas[top : top + h, x : x + w] = np.dstack([colour, a * 255]).clip(0, 255).astype(np.uint8)
Image.fromarray(atlas, "RGBA").save(ART / "sky-atlas.png")

print(f"pub const ATLAS_SIZE: [f32; 2] = [{ATLAS_WIDTH}., {half * 2}.];")
for name in ["cloud-0", "cloud-1", "cloud-2", "cloud-3", "cloud-4", "mini-a", "mini-b", "sun"]:
    x, y, w, h = placed[name]
    print(f"// {name}: atlas [{x}, {y}, {w}, {h}]")
