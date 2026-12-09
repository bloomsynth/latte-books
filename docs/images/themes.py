"""Makes docs/images/raw/themes.png, the README's picture of every theme: the dashboard
in Default, Retro, Geek and Ledger, cut into slanted bands, each with its name.

    python docs/images/themes.py default.png retro.png geek.png ledger.png

Each argument is a raw dashboard capture (see CONTRIBUTING.md, "Screenshots"), all the
same size. Then run frame.py. Needs Pillow.
"""

import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).parent
FONT = HERE.parents[1] / "crates" / "latte-ui" / "fonts" / "Inter-SemiBold.otf"
LABELS = ["Default", "Retro", "Geek", "Ledger"]
SLANT = 360  # how far each band's edge leans across the full height
SIDEBAR = 335  # keeps Default's label off the sidebar
S = 4  # supersampling for smooth edges


def main(paths):
    shots = [Image.open(p).convert("RGB") for p in paths]
    w, h = shots[0].size
    # Each band's left edge at the top; the edges lean left going down.
    edges = [None] + [int(w * k / 4) + SLANT // 2 for k in (1, 2, 3)] + [None]

    out = shots[0].convert("RGBA")
    for i in (1, 2, 3):
        x = edges[i] * S
        mask = Image.new("L", (w * S, h * S), 0)
        ImageDraw.Draw(mask).polygon([(x, 0), (w * S, 0), (w * S, h * S), (x - SLANT * S, h * S)], fill=255)
        out.paste(shots[i], (0, 0), mask.resize((w, h), Image.LANCZOS))

    lines = Image.new("RGBA", (w * S, h * S), (0, 0, 0, 0))
    draw = ImageDraw.Draw(lines)
    for i in (1, 2, 3):
        x = edges[i] * S
        draw.line([(x, 0), (x - SLANT * S, h * S)], fill=(255, 255, 255, 235), width=6 * S)
    out.alpha_composite(lines.resize((w, h), Image.LANCZOS))

    font = ImageFont.truetype(str(FONT), 30)
    draw = ImageDraw.Draw(out)
    y = h - 80
    for i, label in enumerate(LABELS):
        left = edges[i] - SLANT * y / h if edges[i] else SIDEBAR
        right = edges[i + 1] - SLANT * y / h if edges[i + 1] else w
        cx = (left + right) / 2
        pw, ph = draw.textlength(label, font=font) + 48, 58
        x0, y0 = cx - pw / 2, y - ph / 2
        draw.rounded_rectangle((x0 + 2, y0 + 6, x0 + pw + 2, y0 + ph + 6), radius=29, fill=(0, 0, 0, 60))
        draw.rounded_rectangle((x0, y0, x0 + pw, y0 + ph), radius=29, fill=(24, 24, 27, 235))
        draw.text((cx, y), label, font=font, fill=(255, 255, 255), anchor="mm")

    out.convert("RGB").save(HERE / "raw" / "themes.png", optimize=True)


if __name__ == "__main__":
    if len(sys.argv) != 5:
        sys.exit(__doc__)
    main(sys.argv[1:])
