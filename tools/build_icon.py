"""Renders the application icon from the mark defined in the UI.

    python tools/build_icon.py
    pnpm tauri icon src-tauri/icon-source.png

The icon and the mark on the boot screen have to be the same drawing. The
previous icon was drawn straight into PIL with its own coordinates, so it was a
second, slightly different mark that nothing kept in step with the first.

The path data comes from `app/src/lib/art/logo.ts` by way of
`tools/mark-paths.mjs`: Python has the image library but cannot import
TypeScript, and Node can. Reading the module with regular expressions was the
first version of this and broke as soon as the mark stopped being a literal
string.

There is no SVG rasteriser in this toolchain, so the script carries a parser
for the small subset of path syntax the mark uses (M, L, H, V, C, Z, absolute
and relative). The plate is the exception: it is a rounded rectangle, and PIL
draws that exactly, so only its corner radius is read from the path.
"""

from __future__ import annotations

import json
import pathlib
import re
import subprocess
import sys

from PIL import Image, ImageDraw

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "src-tauri" / "icon-source.png"

SIZE = 1024
# Drawn large and downsampled: PIL has no antialiasing of its own, and a mark
# with a 20 % corner radius and a swept wing shows every jagged edge.
SUPERSAMPLE = 4
GRID = 32.0  # the mark's own coordinate system


def read_mark() -> dict:
    """Asks Node for the mark, so there is one definition of it."""
    result = subprocess.run(
        ["node", "--experimental-strip-types", str(ROOT / "tools" / "mark-paths.mjs")],
        capture_output=True,
        text=True,
        cwd=ROOT,
    )
    if result.returncode != 0:
        sys.exit(f"mark-paths.mjs failed:\n{result.stderr}")
    return json.loads(result.stdout)


def parse_transform(transform: str) -> tuple[float, float, float]:
    """`translate(dx dy) scale(s)`, which is all the mark uses."""
    match = re.fullmatch(
        r"translate\((-?[\d.]+) (-?[\d.]+)\) scale\((-?[\d.]+)\)", transform.strip()
    )
    if not match:
        sys.exit(f"unexpected transform {transform!r}")
    return float(match.group(1)), float(match.group(2)), float(match.group(3))


TOKEN = re.compile(r"([MLHVCZmlhvcz])|(-?\d*\.?\d+)")


def flatten(path: str, steps: int = 24) -> list[tuple[float, float]]:
    """Turns a path into one polygon.

    Handles the subset the mark uses - M, L, H, V, C, Z, absolute and
    relative. Anything else exits loudly rather than being approximated into a
    wrong shape that nobody notices until it is in a taskbar.
    """
    numbers: list[float] = []
    command = ""
    points: list[tuple[float, float]] = []
    x = y = 0.0

    def cubic(p0, p1, p2, p3):
        for i in range(1, steps + 1):
            t = i / steps
            u = 1 - t
            points.append(
                (
                    u**3 * p0[0] + 3 * u**2 * t * p1[0] + 3 * u * t**2 * p2[0] + t**3 * p3[0],
                    u**3 * p0[1] + 3 * u**2 * t * p1[1] + 3 * u * t**2 * p2[1] + t**3 * p3[1],
                )
            )

    def flush():
        nonlocal x, y, numbers
        if not command or not numbers:
            numbers = []
            return
        rel = command.islower()
        upper = command.upper()
        if upper == "M":
            x = numbers[0] + (x if rel else 0)
            y = numbers[1] + (y if rel else 0)
            points.append((x, y))
        elif upper == "L":
            for i in range(0, len(numbers), 2):
                x = numbers[i] + (x if rel else 0)
                y = numbers[i + 1] + (y if rel else 0)
                points.append((x, y))
        elif upper == "H":
            for value in numbers:
                x = value + (x if rel else 0)
                points.append((x, y))
        elif upper == "V":
            for value in numbers:
                y = value + (y if rel else 0)
                points.append((x, y))
        elif upper == "C":
            for i in range(0, len(numbers), 6):
                ox, oy = (x, y) if rel else (0.0, 0.0)
                c1 = (numbers[i] + ox, numbers[i + 1] + oy)
                c2 = (numbers[i + 2] + ox, numbers[i + 3] + oy)
                end = (numbers[i + 4] + ox, numbers[i + 5] + oy)
                cubic((x, y), c1, c2, end)
                x, y = end
        else:
            sys.exit(f"unsupported path command {command!r} in the mark")
        numbers = []

    for letter, number in TOKEN.findall(path):
        if letter:
            flush()
            if letter in "Zz":
                command = ""
                continue
            command = letter
        else:
            numbers.append(float(number))
    flush()
    return points


def main() -> None:
    mark = read_mark()
    colors = mark["colors"]
    wedge = flatten(mark["wedge"])
    dx, dy, craft_scale = parse_transform(mark["craftTransform"])
    craft = [
        [(px * craft_scale + dx, py * craft_scale + dy) for px, py in flatten(part)]
        for part in mark["craft"]
    ]

    radius_match = re.search(r"A\s*([\d.]+)", mark["plate"])
    if not radius_match:
        sys.exit("no corner radius in MARK_PLATE")
    radius = float(radius_match.group(1))

    side = SIZE * SUPERSAMPLE
    k = side / GRID
    scale = lambda pts: [(px * k, py * k) for px, py in pts]  # noqa: E731

    image = Image.new("RGBA", (side, side), (0, 0, 0, 0))
    draw = ImageDraw.Draw(image)

    # The plate, and the wedge clipped to it - drawn on its own layer and
    # masked, the way the SVG clips it.
    draw.rounded_rectangle([0, 0, side - 1, side - 1], radius=radius * k, fill=colors["plate"])

    mask = Image.new("L", (side, side), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, side - 1, side - 1], radius=radius * k, fill=255)
    wedge_layer = Image.new("RGBA", (side, side), (0, 0, 0, 0))
    ImageDraw.Draw(wedge_layer).polygon(scale(wedge), fill=colors["wedge"])
    image.paste(wedge_layer, (0, 0), Image.composite(wedge_layer.split()[3], mask, mask))

    draw = ImageDraw.Draw(image)
    for part in craft:
        draw.polygon(scale(part), fill=colors["craft"])

    image.resize((SIZE, SIZE), Image.LANCZOS).save(OUT)
    print(f"wrote {OUT.relative_to(ROOT)} ({OUT.stat().st_size} bytes)")
    print("next: pnpm tauri icon src-tauri/icon-source.png")


if __name__ == "__main__":
    main()
