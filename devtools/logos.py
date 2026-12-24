#!/usr/bin/env python3
"""Makes shell/src/logos.txt: the distribution logos Flakes can show.

    devtools/logos.py font-logos.ttf        (needs python-fonttools)

The drawings are from font-logos (https://github.com/lukas-w/font-logos,
public domain); each logo is a trademark of its project. One line per logo:
ID|NAME|CODE POINT IN NERD FONTS|VIEW BOX|SVG PATH
"""
import sys
from pathlib import Path

from fontTools.misc.transform import Transform
from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

# os-release ID -> (code point, name). Others find their family's by ID_LIKE.
LOGOS = {
    "arch": (0xF303, "Arch Linux"),
    "cachyos": (0xF385, "CachyOS"),
    "endeavouros": (0xF322, "EndeavourOS"),
    "manjaro": (0xF312, "Manjaro"),
    "garuda": (0xF337, "Garuda Linux"),
    "artix": (0xF31F, "Artix Linux"),
    "arcolinux": (0xF346, "ArcoLinux"),
    "archcraft": (0xF345, "Archcraft"),
    "xerolinux": (0xF34A, "XeroLinux"),
    "biglinux": (0xF347, "BigLinux"),
    "crystal": (0xF348, "Crystal Linux"),
    "parabola": (0xF340, "Parabola"),
    "hyperbola": (0xF33A, "Hyperbola"),
    "archlabs": (0xF31E, "ArchLabs"),
    "debian": (0xF306, "Debian"),
    "ubuntu": (0xF31B, "Ubuntu"),
    "linuxmint": (0xF30E, "Linux Mint"),
    "pop": (0xF32A, "Pop!_OS"),
    "elementary": (0xF309, "elementary OS"),
    "zorin": (0xF32F, "Zorin OS"),
    "neon": (0xF331, "KDE neon"),
    "kali": (0xF327, "Kali Linux"),
    "parrot": (0xF329, "Parrot OS"),
    "devuan": (0xF307, "Devuan"),
    "mx": (0xF33F, "MX Linux"),
    "raspbian": (0xF315, "Raspberry Pi OS"),
    "deepin": (0xF321, "deepin"),
    "tails": (0xF343, "Tails"),
    "trisquel": (0xF344, "Trisquel"),
    "vanilla": (0xF366, "Vanilla OS"),
    "puppy": (0xF341, "Puppy Linux"),
    "fedora": (0xF30A, "Fedora"),
    "nobara": (0xF380, "Nobara"),
    "rhel": (0xF316, "Red Hat"),
    "centos": (0xF304, "CentOS"),
    "rocky": (0xF32B, "Rocky Linux"),
    "almalinux": (0xF31D, "AlmaLinux"),
    "qubes": (0xF342, "Qubes OS"),
    "opensuse": (0xF314, "openSUSE"),
    "opensuse-tumbleweed": (0xF37D, "openSUSE Tumbleweed"),
    "opensuse-leap": (0xF37E, "openSUSE Leap"),
    "mageia": (0xF310, "Mageia"),
    "nixos": (0xF313, "NixOS"),
    "guix": (0xF325, "Guix"),
    "gentoo": (0xF30D, "Gentoo"),
    "void": (0xF32E, "Void Linux"),
    "alpine": (0xF300, "Alpine Linux"),
    "postmarketos": (0xF374, "postmarketOS"),
    "solus": (0xF32D, "Solus"),
    "slackware": (0xF318, "Slackware"),
    "aosc": (0xF301, "AOSC OS"),
    "freebsd": (0xF30C, "FreeBSD"),
    "linux": (0xF31A, "Tux"),
}


def main() -> None:
    font = TTFont(sys.argv[1])
    glyphs, cmap = font.getGlyphSet(), font.getBestCmap()
    lines = []
    for ident, (code, name) in LOGOS.items():
        glyph = glyphs[cmap[code]]
        flip = Transform(1, 0, 0, -1, 0, 0)  # SVG counts downwards
        path = SVGPathPen(glyphs, ntos=lambda v: f"{v:.1f}".rstrip("0").rstrip("."))
        glyph.draw(TransformPen(path, flip))
        bounds = BoundsPen(glyphs)
        glyph.draw(TransformPen(bounds, flip))
        x0, y0, x1, y1 = bounds.bounds
        # square, so every logo is as big as the others
        side = max(x1 - x0, y1 - y0)
        box = (x0 - (side - (x1 - x0)) / 2, y0 - (side - (y1 - y0)) / 2, side, side)
        lines.append(f"{ident}|{name}|{code:x}|{' '.join(f'{v:.1f}' for v in box)}|{path.getCommands()}")
    out = Path(__file__).resolve().parent.parent / "shell/src/logos.txt"
    out.write_text("\n".join(lines) + "\n")
    print(f"{len(lines)} logos, {out.stat().st_size // 1024} KB: {out}")


main()
