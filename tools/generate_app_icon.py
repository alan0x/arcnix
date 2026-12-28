"""Regenerate Windows/preview assets from the 512x512 SVG (CairoSVG + Pillow)."""
from io import BytesIO
import os
from pathlib import Path

for candidate in (r"C:\Program Files\Inkscape\bin", r"C:\Program Files\GTK3-Runtime Win64\bin"):
    if Path(candidate).is_dir():
        os.environ["PATH"] = f"{candidate}{os.pathsep}{os.environ.get('PATH', '')}"
        if hasattr(os, "add_dll_directory"):
            os.add_dll_directory(candidate)

import cairosvg
from PIL import Image


ROOT = Path(__file__).resolve().parents[1]
ASSETS = ROOT / "crates/arcnix/assets"


def main():
    source = (ASSETS / "arcnix.svg").read_text(encoding="utf-8")
    # README viewers can select a theme that differs from the page background.
    # Keep both face colors visible on light and dark surfaces.
    for name, palette in {
        "dark": {"#EC432E": "#FF5A43", "#F86A56": "#FF806E", "#252D3D": "#7D90AD"},
        "light": {"#EC432E": "#E53924", "#F86A56": "#F4604C", "#252D3D": "#637695"},
    }.items():
        variant = source
        for old, new in palette.items():
            variant = variant.replace(old, new)
        (ASSETS / f"arcnix-{name}.svg").write_text(variant, encoding="utf-8")
    png = cairosvg.svg2png(url=str(ASSETS / "arcnix.svg"), output_width=512, output_height=512)
    (ASSETS / "arcnix.png").write_bytes(png)
    image = Image.open(BytesIO(png)).convert("RGBA")
    image.save(
        ASSETS / "arcnix.ico",
        sizes=[(size, size) for size in (16, 20, 24, 32, 40, 48, 64, 128, 256)],
    )
    print("Generated theme SVGs, arcnix.png (512x512) and arcnix.ico (16–256px) from arcnix.svg")


if __name__ == "__main__":
    main()
