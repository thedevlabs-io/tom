#!/usr/bin/env python3
"""Turns the icons of Lucide and the logos into crates/tom-window/src/shapes.rs. Tom then needs no code for SVG files.

Usage: scripts/build-icons.py <folder of lucide-static, version 1.98.0>
"""
import math
import re
import sys
import xml.etree.ElementTree as xml
from pathlib import Path

ICONS = {
    "ALERT": "circle-alert", "ARROW_DOWN": "arrow-down", "ARROW_RIGHT": "arrow-right", "ARROW_UP": "arrow-up",
    "BOOK": "book-a", "BOT": "bot", "CHECK": "check", "CHEVRON_DOWN": "chevron-down", "CHEVRON_RIGHT": "chevron-right",
    "CIRCLE": "circle", "CIRCLE_CHECK": "circle-check", "COMMAND": "command", "COPY": "copy", "CPU": "cpu",
    "CROSS": "x", "DOWNLOAD": "download", "PENCIL": "pencil", "PEOPLE": "users", "SEARCH": "search",
    "SLIDERS": "sliders-horizontal", "SPEAKER": "volume-2", "TRASH": "trash-2", "WAVEFORM": "audio-lines",
}
LOGOS = {"LOGO": "logo.svg", "THE_DEV_LABS": "thedevlabs.svg"}
ROUND = 0.5522847498


def number(value):
    return f"{value:.3f}".rstrip("0").rstrip(".").replace("-0", "0") if abs(value) < 0.0005 else f"{value:.3f}".rstrip("0").rstrip(".")


def arc(x1, y1, rx, ry, rotation, is_large, is_clockwise, x2, y2):
    """The curves of an SVG arc, as the SVG standard converts them."""
    if (x1, y1) == (x2, y2):
        return []
    angle = math.radians(rotation)
    cos, sin = math.cos(angle), math.sin(angle)
    dx, dy = (x1 - x2) / 2, (y1 - y2) / 2
    px, py = cos * dx + sin * dy, -sin * dx + cos * dy
    size = max(1, math.sqrt((px / rx) ** 2 + (py / ry) ** 2))
    rx, ry = rx * size, ry * size
    top = max(0, (rx * ry) ** 2 - (rx * py) ** 2 - (ry * px) ** 2)
    factor = math.sqrt(top / ((rx * py) ** 2 + (ry * px) ** 2)) * (1 if is_large != is_clockwise else -1)
    cx, cy = factor * rx * py / ry, -factor * ry * px / rx
    mx, my = cos * cx - sin * cy + (x1 + x2) / 2, sin * cx + cos * cy + (y1 + y2) / 2
    start = math.atan2((py - cy) / ry, (px - cx) / rx)
    turn = math.atan2((-py - cy) / ry, (-px - cx) / rx) - start
    if is_clockwise and turn < 0:
        turn += 2 * math.pi
    if not is_clockwise and turn > 0:
        turn -= 2 * math.pi
    count = math.ceil(abs(turn) / (math.pi / 2) - 1e-9)
    step = turn / count
    handle = 4 / 3 * math.tan(step / 4)

    def place(x, y):
        return mx + cos * rx * x - sin * ry * y, my + sin * rx * x + cos * ry * y

    curves = []
    for index in range(count):
        a, b = start + index * step, start + (index + 1) * step
        curves.append(("C", [
            place(math.cos(a) - handle * math.sin(a), math.sin(a) + handle * math.cos(a)),
            place(math.cos(b) + handle * math.sin(b), math.sin(b) - handle * math.cos(b)),
            place(math.cos(b), math.sin(b)),
        ]))
    return curves


def path(data):
    """The commands of a path, with absolute places and only the kinds M, L, C and Z."""
    tokens = re.findall(r"[a-zA-Z]|[-+]?(?:\d+\.\d*|\.\d+|\d+)(?:[eE][-+]?\d+)?", spread_flags(data))
    result, x, y, start, last, command, index = [], 0.0, 0.0, (0.0, 0.0), None, "", 0

    def take(count):
        nonlocal index
        values = [float(token) for token in tokens[index:index + count]]
        index += count
        return values

    while index < len(tokens):
        if tokens[index].isalpha():
            command = tokens[index]
            index += 1
        kind, is_relative = command.upper(), command.islower()
        ox, oy = (x, y) if is_relative else (0.0, 0.0)
        handle = None
        if kind == "Z":
            result.append(("Z", []))
            x, y = start
        elif kind in "ML":
            x, y = (a + b for a, b in zip(take(2), (ox, oy)))
            result.append((kind, [(x, y)]))
            if kind == "M":
                start, command = (x, y), "l" if is_relative else "L"
        elif kind == "H":
            x = take(1)[0] + ox
            result.append(("L", [(x, y)]))
        elif kind == "V":
            y = take(1)[0] + oy
            result.append(("L", [(x, y)]))
        elif kind in "CS":
            values = take(6 if kind == "C" else 4)
            points = [(values[i] + ox, values[i + 1] + oy) for i in range(0, len(values), 2)]
            if kind == "S":
                points.insert(0, (2 * x - last[0], 2 * y - last[1]) if last else (x, y))
            result.append(("C", points))
            handle, (x, y) = points[1], points[2]
        elif kind in "QT":
            values = take(4 if kind == "Q" else 2)
            points = [(values[i] + ox, values[i + 1] + oy) for i in range(0, len(values), 2)]
            middle = points[0] if kind == "Q" else (2 * x - last[0], 2 * y - last[1]) if last else (x, y)
            end = points[-1]
            handles = [(p + 2 / 3 * (m - p), q + 2 / 3 * (n - q)) for (p, q), (m, n) in (((x, y), middle), (end, middle))]
            result.append(("C", [*handles, end]))
            handle, (x, y) = middle, end
        elif kind == "A":
            rx, ry, rotation, is_large, is_clockwise, ex, ey = take(7)
            result += arc(x, y, rx, ry, rotation, bool(is_large), bool(is_clockwise), ex + ox, ey + oy)
            x, y = ex + ox, ey + oy
        last = handle
    return result


def spread_flags(data):
    """An arc has two numbers that are 0 or 1, which SVG files write without a space after them."""
    value = r"[-+]?(?:\d+\.\d*|\.\d+|\d+)"
    separator = r"[\s,]*"

    def spread(match):
        arcs = re.findall(rf"({value}){separator}({value}){separator}({value}){separator}([01]){separator}([01]){separator}"
                          rf"({value}){separator}({value})", match.group(2))
        return match.group(1) + " " + " ".join(" ".join(each) for each in arcs) + " "

    return re.sub(r"([aA])([^a-zA-Z]*)", spread, data)


def rounded(x, y, width, height, radius):
    handle = radius * (1 - ROUND)
    right, bottom = x + width, y + height
    if radius == 0:
        return [("M", [(x, y)]), ("L", [(right, y)]), ("L", [(right, bottom)]), ("L", [(x, bottom)]), ("Z", [])]
    return [
        ("M", [(x + radius, y)]), ("L", [(right - radius, y)]),
        ("C", [(right - handle, y), (right, y + handle), (right, y + radius)]), ("L", [(right, bottom - radius)]),
        ("C", [(right, bottom - handle), (right - handle, bottom), (right - radius, bottom)]), ("L", [(x + radius, bottom)]),
        ("C", [(x + handle, bottom), (x, bottom - handle), (x, bottom - radius)]), ("L", [(x, y + radius)]),
        ("C", [(x, y + handle), (x + handle, y), (x + radius, y)]), ("Z", []),
    ]


def shape(element):
    value = lambda name: float(element.get(name, 0))
    kind = element.tag.split("}")[-1]
    if kind == "path":
        return path(element.get("d"))
    if kind == "line":
        return [("M", [(value("x1"), value("y1"))]), ("L", [(value("x2"), value("y2"))])]
    if kind == "circle":
        x, y, radius = value("cx"), value("cy"), value("r")
        return rounded(x - radius, y - radius, 2 * radius, 2 * radius, radius)
    if kind == "rect":
        return rounded(value("x"), value("y"), value("width"), value("height"), value("rx"))
    raise SystemExit(f"This script doesn't know <{kind}>.")


def written(commands, scale=1.0, move=(0.0, 0.0)):
    return "".join(
        kind + " ".join(f"{number(x * scale + move[0])} {number(y * scale + move[1])}" for x, y in points)
        for kind, points in commands)


def parts(element, inherited, scale, move):
    """The filled and stroked paths of a logo."""
    style = {name: element.get(name, inherited.get(name)) for name in ("fill", "stroke", "stroke-width")}
    if transform := element.get("transform"):
        shift = [float(value) for value in re.search(r"translate\(([^)]*)\)", transform).group(1).split()]
        move = (move[0] + scale * shift[0], move[1] + scale * shift[1])
        scale *= float(re.search(r"scale\(([^)]*)\)", transform).group(1))
    if element.tag.split("}")[-1] in ("svg", "g"):
        for child in element:
            yield from parts(child, style, scale, move)
        return
    line = written(shape(element), scale, move)
    if style["fill"] and style["fill"] != "none":
        yield style["fill"], None, line
    if style["stroke"]:
        yield style["stroke"], scale * float(style["stroke-width"]), line


def icon_lines(folder):
    for name, file in ICONS.items():
        elements = list(xml.parse(folder / "icons" / f"{file}.svg").getroot())
        yield f'pub const {name}: &str = "{"".join(written(shape(element)) for element in elements)}";'


def logo_lines():
    for name, file in LOGOS.items():
        root = xml.parse(Path(__file__).parent.parent / "Resources" / file).getroot()
        size = float(root.get("viewBox").split()[2])
        yield f"pub const {name}: Logo = Logo {{\n    size: {size},\n    parts: &["
        for color, width, line in parts(root, {}, 1.0, (0.0, 0.0)):
            stroke = "None" if width is None else f"Some({number(width)})"
            stroke = stroke.replace(")", ".0)") if width is not None and "." not in stroke else stroke
            yield f'        Part {{ color: 0x{color[1:3]}_{color[3:]}, stroke: {stroke}, path: "{line}" }},'
        yield "    ],\n};"


HEADER = """//! Made by scripts/build-icons.py. The icons come from Lucide 1.98.0, and are lines on a field of 24 by 24.
//!
//! In a path, M moves the pen, L draws a line, C draws a curve and Z goes back to where the pen was put down.

/// A drawing with colours of its own.
pub struct Logo {
    /// How wide and high the field is.
    pub size: f32,
    pub parts: &'static [Part],
}

pub struct Part {
    pub color: u32,
    /// How thick the line is, or nothing if the shape is filled.
    pub stroke: Option<f32>,
    pub path: &'static str,
}
"""

if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    lines = [HEADER, *icon_lines(Path(sys.argv[1])), "", *logo_lines()]
    target = Path(__file__).parent.parent / "crates/tom-window/src/shapes.rs"
    target.write_text("\n".join(lines) + "\n")
    print(f"Wrote {target}")
