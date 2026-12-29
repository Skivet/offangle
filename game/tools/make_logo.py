#!/usr/bin/env python3
"""Draws the logo and every file made from it. Needs Pillow: game/tools/make_logo.py

The mark is an O with cut corners, split by a slash, with its halves moved apart
along it. The name repeats that: OFF, a slash at the same angle, ANGLE.

    game/icon.png               the window
    game/logo.png               the menu
    game/start.png              the screen while the game starts
    game/tools/logo/icon.ico    the Windows program
    game/tools/logo/icon_mac.png    the Mac app, with the margin Macs expect
    docs/images/logo.png        the top of the README
"""

import math
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFont

GAME = Path(__file__).resolve().parent.parent
FONT = GAME / "tools/logo/Tomorrow-BoldItalic.ttf"

CYAN, PINK, WHITE = "#22E6E0", "#FF2E88", "#F4F6FF"
TOP, BOTTOM = "#24123F", "#0C0819"

# Everything is drawn this much larger and then shrunk, for smooth edges.
FINE = 4
# Along the slash, and across it to the right.
ALONG = math.cos(math.radians(66)), -math.sin(math.radians(66))
ACROSS = -ALONG[1], ALONG[0]
LEAN = ALONG[0] / -ALONG[1]


def shrink(image, size):
    return image.resize(size, Image.LANCZOS)


def mark(size):
    """The mark on nothing. Small ones are heavier, so the slash stays visible."""
    if size < 48:
        width, gap, shift, bar, reach, radius = 74, 46, 24, 25, 228, 150
    else:
        width, gap, shift, bar, reach, radius = 56, 34, 26, 15, 205, 138
    whole = size * FINE
    scale = whole / 512

    def band(start, end, left, right):
        """A piece of the slash's direction, as corners."""
        return [((256 + ALONG[0] * a + ACROSS[0] * b) * scale, (256 + ALONG[1] * a + ACROSS[1] * b) * scale)
                for a, b in ((start, left), (end, left), (end, right), (start, right))]

    def corners(x, y, grow):
        w, h, cut = radius - 4 + grow, radius + 2 + grow, 62 + grow * (2 - math.sqrt(2))
        return [(px * scale, py * scale) for px, py in (
            (x - w + cut, y - h), (x + w - cut, y - h), (x + w, y - h + cut), (x + w, y + h - cut),
            (x + w - cut, y + h), (x - w + cut, y + h), (x - w, y + h - cut), (x - w, y - h + cut))]

    image = Image.new("RGBA", (whole, whole), (0, 0, 0, 0))
    for side, color in ((-1, CYAN), (1, PINK)):
        x, y = 256 + ALONG[0] * side * shift, 256 + ALONG[1] * side * shift
        ring = Image.new("L", (whole, whole), 0)
        draw = ImageDraw.Draw(ring)
        draw.polygon(corners(x, y, width / 2), fill=255)
        draw.polygon(corners(x, y, -width / 2), fill=0)
        half = Image.new("L", (whole, whole), 0)
        ImageDraw.Draw(half).polygon(band(-900, 900, *sorted((side * gap, side * 900))), fill=255)
        image.paste(Image.new("RGBA", (whole, whole), color), (0, 0), ImageChops.multiply(ring, half))
    ImageDraw.Draw(image).polygon(band(-reach, reach, -bar, bar), fill=WHITE)
    return shrink(image, (size, size))


def icon(size):
    """The mark on a dark tile with round corners."""
    shades = Image.new("RGB", (1, 2))
    shades.putpixel((0, 0), tuple(bytes.fromhex(TOP[1:])))
    shades.putpixel((0, 1), tuple(bytes.fromhex(BOTTOM[1:])))
    column = Image.new("RGB", (1, size))
    for y in range(size):
        part = y / max(size - 1, 1)
        column.putpixel((0, y), tuple(round(a + (b - a) * part)
                                      for a, b in zip(shades.getpixel((0, 0)), shades.getpixel((0, 1)))))
    tile = column.resize((size, size)).convert("RGBA")
    tile.alpha_composite(mark(size))
    shape = Image.new("L", (size * FINE, size * FINE), 0)
    ImageDraw.Draw(shape).rounded_rectangle((0, 0, size * FINE - 1, size * FINE - 1), size * FINE * 104 // 512, fill=255)
    tile.putalpha(shrink(shape, (size, size)))
    return tile


def logo(width):
    """The mark and the name beside it, on nothing, cut to size."""
    cap = 124 * FINE
    font = ImageFont.truetype(str(FONT), 1000)
    font = ImageFont.truetype(str(FONT), round(1000 * cap / -font.getbbox("H", anchor="ls")[1]))
    box = round(cap * 140 / 62)
    image = Image.new("RGBA", (cap * 12, box), (0, 0, 0, 0))
    image.alpha_composite(mark(box))
    draw = ImageDraw.Draw(image)
    middle = box / 2
    x = cap * 170 / 62
    draw.text((x, middle + cap / 2), "OFF", font=font, fill=CYAN, anchor="ls")
    x += font.getlength("OFF") + cap * 0.10
    tall, thick = cap * 1.30, cap * 0.20
    draw.polygon([(x, middle + tall / 2), (x + thick, middle + tall / 2),
                  (x + thick + tall * LEAN, middle - tall / 2), (x + tall * LEAN, middle - tall / 2)], fill=WHITE)
    x += thick + tall * LEAN - cap * 0.02
    draw.text((x, middle + cap / 2), "ANGLE", font=font, fill=PINK, anchor="ls")
    image = image.crop(image.getbbox())
    return shrink(image, (width, round(width * image.height / image.width)))


def centered(image, size, color):
    """Something in the middle of a picture; color None leaves the rest empty."""
    whole = Image.new("RGBA", size, color or (0, 0, 0, 0))
    whole.alpha_composite(image, ((size[0] - image.width) // 2, (size[1] - image.height) // 2))
    return whole


def main():
    icon(256).save(GAME / "icon.png", optimize=True)
    logo(1320).save(GAME / "logo.png", optimize=True)
    centered(logo(1080), (2560, 1440), BOTTOM).convert("RGB").save(GAME / "start.png", optimize=True)
    sizes = [icon(size) for size in (256, 128, 64, 48, 32, 16)]
    sizes[0].save(GAME / "tools/logo/icon.ico", sizes=[each.size for each in sizes], append_images=sizes[1:])
    centered(icon(824), (1024, 1024), None).save(GAME / "tools/logo/icon_mac.png", optimize=True)
    banner = Image.new("RGBA", (1600 * 2, 400 * 2), (0, 0, 0, 0))
    ImageDraw.Draw(banner).rounded_rectangle((0, 0, 3199, 799), 64, fill=BOTTOM)
    banner = shrink(banner, (1600, 400))
    banner.alpha_composite(centered(logo(1080), (1600, 400), None))
    banner.save(GAME.parent / "docs/images/logo.png", optimize=True)


main()
