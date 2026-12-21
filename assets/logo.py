"""Render the rat-warp logo: an ASCII rat dashing through warp streaks.

The same character grid renders as readable glyphs at large sizes and as
pixel blocks at tray sizes. Run `python3 assets/logo.py` to regenerate.
"""

from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

# '#' rat body, 'o' ear rim (or eye inside the head), '=' / '-' warp streaks, '~' tail, '.' empty.
GRID = """\
.............oo.....
............o##o....
====.....########...
.......###########..
===..#########o####.
....################
--..##############..
...############.....
..~~.##.....##......
~~..................
"""

BG = (14, 16, 20)
ORANGE = (246, 130, 31)
AMBER = (255, 184, 77)
EMBER = (140, 70, 20)

GLYPH = {"#": "#", "o": "o", "=": "=", "-": "-", "~": "~"}
COLOR = {"#": ORANGE, "o": AMBER, "=": AMBER, "-": EMBER, "~": ORANGE}
EYE = (4, 14)  # (row, col) drawn as a dark hole

OUT = Path(__file__).parent
MONO_FONTS = [
    "/usr/share/fonts/TTF/JetBrainsMono-ExtraBold.ttf",
    "/usr/share/fonts/TTF/DejaVuSansMono-Bold.ttf",
    "/usr/share/fonts/dejavu/DejaVuSansMono-Bold.ttf",
]


def rows():
    return [line for line in GRID.splitlines() if line]


def font(size):
    for path in MONO_FONTS:
        if Path(path).exists():
            return ImageFont.truetype(path, size)
    return ImageFont.load_default(size)


def render(size, glyphs):
    """Draw the grid centered on a rounded dark tile.

    glyphs=True draws characters (logo, large icons); False draws solid
    blocks, which stay crisp at 16-48 px.
    """
    scale = 4
    s = size * scale
    img = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle((0, 0, s - 1, s - 1), radius=int(s * 0.22), fill=BG)

    grid = rows()
    cols = max(len(r) for r in grid)
    pad = s * 0.08
    cell_w = (s - 2 * pad) / cols
    cell_h = cell_w * (1.55 if glyphs else 1.0)
    top = (s - cell_h * len(grid)) / 2
    f = font(int(cell_h * 0.95))

    for y, line in enumerate(grid):
        for x, ch in enumerate(line):
            if ch == ".":
                continue
            color = BG if (y, x) == EYE else COLOR[ch]
            x0, y0 = pad + x * cell_w, top + y * cell_h
            if glyphs:
                bbox = d.textbbox((0, 0), GLYPH[ch], font=f)
                gx = x0 + (cell_w - (bbox[2] - bbox[0])) / 2 - bbox[0]
                gy = y0 + (cell_h - (bbox[3] - bbox[1])) / 2 - bbox[1]
                d.text((gx, gy), GLYPH[ch], font=f, fill=color)
            elif ch in "=-~":
                h = cell_h * 0.38
                d.rectangle((x0, y0 + (cell_h - h) / 2, x0 + cell_w, y0 + (cell_h + h) / 2), fill=color)
            else:
                d.rectangle((x0, y0, x0 + cell_w + 0.5, y0 + cell_h + 0.5), fill=color)
    return img.resize((size, size), Image.LANCZOS)


def main():
    icons = OUT / "icons"
    icons.mkdir(exist_ok=True)
    for size in (16, 22, 24, 32, 48, 64, 128, 256, 512):
        render(size, glyphs=size >= 128).save(icons / f"rat-warp-{size}.png")
    render(512, glyphs=True).save(OUT / "logo.png")
    print("\n".join(rows()))


if __name__ == "__main__":
    main()
