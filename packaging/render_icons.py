"""Regenerate embedded icons from SVG with PyGObject, librsvg and Cairo."""
from pathlib import Path
import struct
import cairo
import gi

gi.require_version("Rsvg", "2.0")
from gi.repository import Rsvg

root = Path(__file__).resolve().parent
for name, size in (("scarlett-rs", 128), ("tray", 32), ("tray-white", 32)):
    image = Rsvg.Handle.new_from_file(str(root / (name + ".svg")))
    surface = cairo.ImageSurface(cairo.FORMAT_ARGB32, size, size)
    viewport = Rsvg.Rectangle()
    viewport.width = viewport.height = size
    image.render_document(cairo.Context(surface), viewport)
    if size == 128:
        surface.write_to_png(str(root / (name + ".png")))
    else:
        pixels = bytearray()
        for (value,) in struct.iter_unpack("=I", surface.get_data()):
            alpha = value >> 24
            pixels.append(alpha)
            for shift in (16, 8, 0):
                channel = (value >> shift) & 255
                pixels.append(round(channel * 255 / alpha) if alpha else 0)
        (root / (name + ".argb")).write_bytes(pixels)
