"""Generate the Shortwave app icon set (run with Pillow + numpy)."""
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
ICONS = ROOT / "icons"
ICONS.mkdir(exist_ok=True)

S = 1024
# Warm broadcast gradient (amber -> coral), sampled from the same palette as the UI.
top = np.array([255, 184, 92], dtype=np.float32)
bottom = np.array([244, 94, 72], dtype=np.float32)
y, x = np.mgrid[0:S, 0:S].astype(np.float32)
t = np.clip((x * 0.35 + y * 0.65) / S, 0, 1)[..., None]
rgb = top * (1 - t) + bottom * t
# Soft highlight in the upper-left corner.
glow = np.exp(-(((x - 230) ** 2 + (y - 170) ** 2) / (2 * 260 ** 2)))[..., None]
rgb = np.clip(rgb + glow * 38, 0, 255).astype(np.uint8)
img = Image.fromarray(rgb, "RGB").convert("RGBA")

mask = Image.new("L", (S, S), 0)
ImageDraw.Draw(mask).rounded_rectangle([32, 32, S - 32, S - 32], radius=224, fill=255)
img.putalpha(mask)

# Broadcast symbol: a source dot with three radiating arcs, drawn supersampled.
layer = Image.new("RGBA", (S, S), (0, 0, 0, 0))
d = ImageDraw.Draw(layer)
cx, cy = 390, 512
d.ellipse([cx - 64, cy - 64, cx + 64, cy + 64], fill=(255, 255, 255, 255))
for radius, width, alpha in [(170, 54, 255), (292, 50, 235), (414, 46, 190)]:
    d.arc([cx - radius, cy - radius, cx + radius, cy + radius], start=-43, end=43,
          fill=(255, 255, 255, alpha), width=width)
# Round the arc caps so the mark stays soft at small sizes.
for radius, width, alpha in [(170, 54, 255), (292, 50, 235), (414, 46, 190)]:
    import math
    for ang in (-43, 43):
        px = cx + radius * math.cos(math.radians(ang))
        py = cy + radius * math.sin(math.radians(ang))
        d.ellipse([px - width / 2, py - width / 2, px + width / 2, py + width / 2], fill=(255, 255, 255, alpha))
# Subtle drop shadow under the symbol.
shadow = layer.split()[3].filter(ImageFilter.GaussianBlur(14))
shadow_layer = Image.new("RGBA", (S, S), (90, 24, 0, 0))
shadow_layer.putalpha(shadow.point(lambda a: int(a * 0.25)))
img = Image.alpha_composite(img, Image.new("RGBA", (S, S), (0, 0, 0, 0)))
img.alpha_composite(shadow_layer, (0, 12))
img.alpha_composite(layer)
img = img.filter(ImageFilter.GaussianBlur(0.35))

# High-resolution source + Tauri / Windows icon set.
img.resize((512, 512), Image.LANCZOS).save(ICONS / "icon.png")
img.resize((256, 256), Image.LANCZOS).save(ICONS / "128x128@2x.png")
img.resize((128, 128), Image.LANCZOS).save(ICONS / "128x128.png")
img.resize((32, 32), Image.LANCZOS).save(ICONS / "32x32.png")
img.save(ICONS / "icon.ico", format="ICO", sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
print("Icons written to", ICONS)
