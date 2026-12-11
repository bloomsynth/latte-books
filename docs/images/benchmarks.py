"""Makes docs/images/benchmarks.svg, the README's comparison with Frappe Books.

    python docs/images/benchmarks.py

The top panel races the two apps opening a company, in real time: each bar is a clock
that stops when that app's window is ready. Below it, memory and installer size. The
numbers are the ones in docs/BENCHMARKS.md; change them there and here together.

The SVG carries a subset of Inter, the app's own font, so it looks the same on every
machine; GitHub shows SVGs as images, which can't load fonts from anywhere else. It
follows the reader's light or dark setting, and holds still for reduced motion.
Needs fontTools and brotli (pip install fonttools brotli).
"""

import base64
import io
import re
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont

HERE = Path(__file__).parent
FONTS = HERE.parents[1] / "crates" / "latte-ui" / "fonts"
OUT = HERE / "benchmarks.svg"

# Seconds until a company's window is ready, and megabytes.
OPEN = {"latte": 0.8, "frappe": 7.1}
MEMORY = {"latte": 18, "frappe": 150}
INSTALLER = {"latte": 25, "frappe": 76}

W = 880  # view box width
PAD = 40
CYCLE = 10.5  # seconds per race, including the pause before it runs again

# The race lanes: 8 seconds across.
LANE_X, LANE_W, SECONDS = 172, 600, 8
PX_PER_S = LANE_W / SECONDS


def font_face(weight, file, text):
    """An @font-face rule with `file` cut down to the characters in `text`, as WOFF2."""
    font = TTFont(FONTS / file)
    options = subset.Options()
    options.flavor = "woff2"
    options.layout_features = ["kern", "tnum", "liga", "calt"]
    options.name_IDs = []
    sub = subset.Subsetter(options)
    sub.populate(text=text)
    sub.subset(font)
    font.flavor = "woff2"
    buf = io.BytesIO()
    font.save(buf)
    data = base64.b64encode(buf.getvalue()).decode()
    return (
        f"@font-face {{ font-family: 'Inter Latte'; font-weight: {weight}; "
        f"src: url(data:font/woff2;base64,{data}) format('woff2'); }}"
    )


def pct(seconds):
    return f"{seconds / CYCLE * 100:.2f}%"


def fmt(n):
    return f"{n:g}"


def ratio(a, b):
    r = b / a
    return f"{r:.0f}×" if r >= 3 else f"{r:.1f}×"


def race():
    """The top panel: both apps opening, bars growing in real time."""
    out = []
    y0 = PAD
    speedup = ratio(OPEN["latte"], OPEN["frappe"])
    out.append(f'<text class="h1" x="{PAD}" y="{y0 + 22}">Opening a company</text>')
    out.append(
        f'<text class="sub" x="{PAD}" y="{y0 + 46}">'
        "Until the window is ready. Played back in real time.</text>"
    )
    out.append(
        f'<text class="big" x="{W - PAD}" y="{y0 + 34}" text-anchor="end">'
        f'{speedup}<tspan class="big-unit" dx="8">faster</tspan></text>'
    )

    lanes = [("latte", "Latte Books", y0 + 80), ("frappe", "Frappe Books", y0 + 124)]
    for key, name, y in lanes:
        secs = OPEN[key]
        w = secs * PX_PER_S
        done = pct(secs)
        out.append(f'<text class="name {key}-name" x="{PAD}" y="{y + 19}">{name}</text>')
        out.append(
            f'<rect class="track" x="{LANE_X}" y="{y}" width="{LANE_W}" height="28" rx="6"/>'
        )
        if key == "frappe":
            # Once Latte is ready, Frappe Books is still on its way; the bar covers this.
            out.append(
                f'<text class="waiting" x="{LANE_X + LANE_W - 14}" y="{y + 19}" '
                f'text-anchor="end">still opening…</text>'
            )
            out.append(
                f"<style>@keyframes waiting {{ 0%, {pct(OPEN['latte'] + 0.2)} {{ opacity: 0 }}"
                f" {pct(OPEN['latte'] + 0.5)}, {pct(secs - 0.6)} {{ opacity: 1 }}"
                f" {pct(secs - 0.3)}, 100% {{ opacity: 0 }} }}</style>"
            )
        out.append(
            f'<rect class="bar {key} run-{key}" x="{LANE_X}" y="{y}" '
            f'width="{w:.1f}" height="28" rx="6"/>'
        )
        # The time, shown once this app's window is ready.
        out.append(
            f'<g class="stamp stamp-{key}">'
            f'<text class="val" x="{LANE_X + w + 12:.1f}" y="{y + 19}">{fmt(secs)} s'
            f'<tspan class="ready" dx="8">ready</tspan></text></g>'
        )
        out.append(
            f"<style>"
            f"@keyframes run-{key} {{ 0% {{ transform: scaleX(0) }} {done} {{ transform: scaleX(1) }}"
            f" 93% {{ transform: scaleX(1); opacity: 1 }} 100% {{ transform: scaleX(1); opacity: 0 }} }}"
            f"@keyframes stamp-{key} {{ 0%, {pct(secs - 0.001)} {{ opacity: 0 }}"
            f" {pct(secs + 0.25)}, 93% {{ opacity: 1 }} 100% {{ opacity: 0 }} }}"
            f"</style>"
        )

    # The clock: a tick every second.
    axis_y = y0 + 170
    out.append(
        f'<line class="axis" x1="{LANE_X}" y1="{axis_y}" x2="{LANE_X + LANE_W}" y2="{axis_y}"/>'
    )
    for s in range(SECONDS + 1):
        x = LANE_X + s * PX_PER_S
        out.append(f'<line class="axis" x1="{x:.1f}" y1="{axis_y}" x2="{x:.1f}" y2="{axis_y + 5}"/>')
        if s % 2 == 0:
            label = f"{s} s" if s in (0, SECONDS) else str(s)
            out.append(
                f'<text class="tick" x="{x:.1f}" y="{axis_y + 21}" text-anchor="middle">{label}</text>'
            )
    return out, axis_y + 21


def pair(x, y, width, title, sub, values, unit, word):
    """One static comparison: a heading with the ratio, and a bar for each app."""
    out = []
    r = ratio(values["latte"], values["frappe"])
    out.append(f'<text class="h2" x="{x}" y="{y + 18}">{title}</text>')
    out.append(f'<text class="sub" x="{x}" y="{y + 40}">{sub}</text>')
    out.append(
        f'<text class="mid" x="{x + width}" y="{y + 22}" text-anchor="end">'
        f'{r}<tspan class="mid-unit" dx="6">{word}</tspan></text>'
    )
    bar_x, bar_max = x + 112, width - 112 - 62
    top = max(values.values())
    for i, (key, name) in enumerate([("latte", "Latte Books"), ("frappe", "Frappe Books")]):
        ry = y + 64 + i * 34
        w = max(values[key] / top * bar_max, 6)
        out.append(f'<text class="name {key}-name" x="{x}" y="{ry + 16}">{name}</text>')
        out.append(f'<rect class="bar {key}" x="{bar_x}" y="{ry}" width="{w:.1f}" height="22" rx="5"/>')
        out.append(
            f'<text class="val" x="{bar_x + w + 10:.1f}" y="{ry + 16}">{fmt(values[key])} {unit}</text>'
        )
    return out, y + 64 + 34 + 22


def main():
    body, bottom = race()
    rule_y = bottom + 30
    body.append(f'<line class="rule" x1="{PAD}" y1="{rule_y}" x2="{W - PAD}" y2="{rule_y}"/>')
    col_w = (W - 2 * PAD - 56) / 2
    top = rule_y + 32
    a, end = pair(PAD, top, col_w, "Memory in use", "With a company open, in Task Manager",
                  MEMORY, "MB", "less")
    b, _ = pair(PAD + col_w + 56, top, col_w, "Windows installer", "The download, in megabytes",
                INSTALLER, "MB", "smaller")
    body += a + b
    H = end + PAD

    text = "".join(re.findall(r">([^<]+)<", "".join(body))) + "0123456789 ×.sMB"
    faces = "\n    ".join(
        font_face(wt, f, text)
        for wt, f in [(400, "Inter-Regular.otf"), (600, "Inter-SemiBold.otf"), (700, "Inter-Bold.otf")]
    )

    desc = (
        f"Opening a company until the window is ready: Latte Books {fmt(OPEN['latte'])} seconds, "
        f"Frappe Books {fmt(OPEN['frappe'])} seconds, {ratio(OPEN['latte'], OPEN['frappe'])} faster. "
        f"Memory with a company open: Latte Books {MEMORY['latte']} MB, Frappe Books "
        f"{MEMORY['frappe']} MB. Windows installer: Latte Books {INSTALLER['latte']} MB, "
        f"Frappe Books {INSTALLER['frappe']} MB."
    )
    lt, fr = OPEN["latte"], OPEN["frappe"]
    svg = f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" height="{H}" role="img" aria-labelledby="t d">
  <title id="t">Latte Books against Frappe Books</title>
  <desc id="d">{desc}</desc>
  <style>
    {faces}
    svg {{ font-family: 'Inter Latte', -apple-system, 'Segoe UI', Helvetica, Arial, sans-serif;
          font-variant-numeric: tabular-nums; --ink: #1f2328; --soft: #59636e; --line: #d1d9e0;
          --card: #ffffff; --track: #f1f3f5; --latte: #b4652a; --frappe: #b7bfc8; }}
    @media (prefers-color-scheme: dark) {{
      svg {{ --ink: #f0f3f6; --soft: #9198a1; --line: #30363d; --card: #0d1117;
            --track: #1c2128; --latte: #e0a065; --frappe: #4b535d; }}
    }}
    .card {{ fill: var(--card); stroke: var(--line); }}
    .h1 {{ font-size: 22px; font-weight: 700; fill: var(--ink); letter-spacing: -0.02em; }}
    .h2 {{ font-size: 17px; font-weight: 600; fill: var(--ink); letter-spacing: -0.01em; }}
    .sub {{ font-size: 14px; fill: var(--soft); }}
    .big {{ font-size: 44px; font-weight: 700; fill: var(--latte); letter-spacing: -0.03em; }}
    .big-unit {{ font-size: 20px; font-weight: 600; letter-spacing: -0.01em; }}
    .mid {{ font-size: 26px; font-weight: 700; fill: var(--latte); letter-spacing: -0.02em; }}
    .mid-unit {{ font-size: 15px; font-weight: 600; letter-spacing: 0; }}
    .name {{ font-size: 15px; fill: var(--soft); }}
    .latte-name {{ fill: var(--ink); font-weight: 600; }}
    .val {{ font-size: 15px; font-weight: 600; fill: var(--ink); }}
    .waiting {{ font-size: 13px; fill: var(--soft); font-style: normal; opacity: 0;
               animation: waiting {CYCLE}s linear infinite; }}
    .ready {{ font-size: 13px; font-weight: 400; fill: var(--soft); }}
    .tick {{ font-size: 12.5px; fill: var(--soft); }}
    .axis, .rule {{ stroke: var(--line); stroke-width: 1; }}
    .track {{ fill: var(--track); }}
    .latte {{ fill: var(--latte); }}
    .frappe {{ fill: var(--frappe); }}
    .run-latte, .run-frappe {{ transform-box: fill-box; transform-origin: left center; }}
    .run-latte {{ animation: run-latte {CYCLE}s linear infinite; }}
    .run-frappe {{ animation: run-frappe {CYCLE}s linear infinite; }}
    .stamp-latte {{ animation: stamp-latte {CYCLE}s linear infinite; }}
    .stamp-frappe {{ animation: stamp-frappe {CYCLE}s linear infinite; }}
    @media (prefers-reduced-motion: reduce) {{
      .run-latte, .run-frappe, .stamp-latte, .stamp-frappe, .waiting {{ animation: none; }}
    }}
  </style>
  <rect class="card" x="0.5" y="0.5" width="{W - 1}" height="{H - 1}" rx="14"/>
  {chr(10).join("  " + line for line in body).strip()}
</svg>
"""
    OUT.write_text(svg, encoding="utf-8")
    print(f"wrote {OUT} ({len(svg) // 1024} KB); latte {lt} s, frappe {fr} s")


if __name__ == "__main__":
    main()
