#!/usr/bin/env python3
"""Rebuild restazy platform icons from the root logo.png (requires Pillow)."""

from io import BytesIO
from pathlib import Path
import struct

from PIL import Image


ROOT = Path(__file__).resolve().parents[1]
LOGO = ROOT / "logo.png"
ASSETS = ROOT / "crates/desktop/assets/app-icon"
SIZES = (16, 24, 32, 48, 64, 128, 256, 512, 1024)
WINDOWS_SIZES = (16, 24, 32, 48, 64, 128, 256)


def artwork():
    source = Image.open(LOGO).convert("RGBA")
    # The supplied logo is 3:2 with the artwork centered in a square region.
    cx, cy = source.width // 2, source.height // 2
    half = min(source.width, source.height) // 2 - 32
    icon = source.crop((cx - half, cy - half, cx + half, cy + half))
    pixels = icon.load()
    for y in range(icon.height):
        for x in range(icon.width):
            r, g, b, _ = pixels[x, y]
            if max(r, g, b) < 10:
                pixels[x, y] = (0, 0, 0, 0)
    return icon


def resized(icon, size):
    return icon.resize((size, size), Image.Resampling.LANCZOS)


def png_bytes(image):
    buffer = BytesIO()
    image.save(buffer, format="PNG")
    return buffer.getvalue()


def main():
    icon = artwork()
    source_dir = ASSETS / "source"
    source_dir.mkdir(parents=True, exist_ok=True)
    resized(icon, 1024).save(source_dir / "restazy-logo.png")

    for size in SIZES:
        if size > 512:
            continue
        destination = ASSETS / "linux/hicolor" / f"{size}x{size}" / "apps"
        destination.mkdir(parents=True, exist_ok=True)
        resized(icon, size).save(destination / "dev.restazy.desktop.png")

    windows = ASSETS / "windows"
    windows.mkdir(parents=True, exist_ok=True)
    frames = [resized(icon, size) for size in WINDOWS_SIZES]
    png_dir = windows / "png"
    png_dir.mkdir(parents=True, exist_ok=True)
    chunks = []
    entries = []
    offset = 6 + 16 * len(WINDOWS_SIZES)
    for size, frame in zip(WINDOWS_SIZES, frames):
        data = png_bytes(frame)
        frame.save(png_dir / f"restazy-{size}.png")
        dimension = size if size < 256 else 0
        entries.append(
            struct.pack("<BBBBHHII", dimension, dimension, 0, 0, 1, 32, len(data), offset)
        )
        chunks.append(data)
        offset += len(data)
    (windows / "restazy.ico").write_bytes(
        struct.pack("<HHH", 0, 1, len(WINDOWS_SIZES))
        + b"".join(entries)
        + b"".join(chunks)
    )

    iconset = ASSETS / "macos/restazy.iconset"
    iconset.mkdir(parents=True, exist_ok=True)
    for size in SIZES:
        for scale in (1, 2):
            if size * scale > 1024:
                continue
            name = f"icon_{size}x{size}"
            if scale == 2:
                name += "@2x"
            resized(icon, size * scale).save(iconset / f"{name}.png")

    entries = [
        (b"ic11", 32), (b"ic12", 64), (b"ic07", 128),
        (b"ic08", 256), (b"ic13", 256), (b"ic09", 512),
        (b"ic14", 512), (b"ic10", 1024),
    ]
    body = b"".join(
        tag + struct.pack(">I", 8 + len(data)) + data
        for tag, size in entries
        for data in (png_bytes(resized(icon, size)),)
    )
    (ASSETS / "macos/restazy.icns").write_bytes(
        b"icns" + struct.pack(">I", 8 + len(body)) + body
    )


if __name__ == "__main__":
    main()
