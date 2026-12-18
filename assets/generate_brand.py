#!/usr/bin/env python3
"""Generate ChillNote brand assets (launcher icon + UI logos).

Deterministic, vector-style artwork drawn with Pillow at 4x and downsampled
with Lanczos for crisp anti-aliased edges. Run from the project root:

    python3 assets/generate_brand.py

Outputs:
    assets/icon.png        256x256 launcher / window icon (transparent)
    assets/logo-dark.png   360x72 wordmark for the dark UI theme
    assets/logo-light.png  360x72 wordmark for the light UI theme
"""

from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

S = 4  # supersampling factor

NAVY = (30, 58, 95, 255)      # #1E3A5F
NAVY_SOFT = (96, 122, 156, 255)
AMBER = (224, 164, 88, 255)   # #E0A458
LIGHT = (143, 180, 232, 255)  # #8FB4E8
WHITE = (255, 255, 255, 255)

HERE = Path(__file__).resolve().parent
LATO = "/usr/share/fonts/truetype/lato/Lato-Semibold.ttf"


def downsample(img: Image.Image, size: tuple[int, int]) -> Image.Image:
    return img.resize(size, Image.Resampling.LANCZOS)


def mark(size: int) -> Image.Image:
    """Square mark: navy tile, white note sheet, amber dog-ear and accents."""
    n = size * S
    img = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)

    # Rounded navy tile.
    m = int(n * 0.025)
    d.rounded_rectangle([m, m, n - m, n - m], radius=int(n * 0.22), fill=NAVY)

    # Note sheet.
    x0, y0 = int(n * 0.285), int(n * 0.205)
    x1, y1 = int(n * 0.715), int(n * 0.795)
    d.rounded_rectangle([x0, y0, x1, y1], radius=int(n * 0.035), fill=WHITE)

    # Folded top-right corner (amber dog-ear).
    fold = int(n * 0.085)
    d.polygon([(x1 - fold, y0), (x1, y0), (x1, y0 + fold)], fill=AMBER)

    # Three short text lines on the sheet.
    lx = int(n * 0.355)
    bar_h = max(2, int(n * 0.022))
    for top, right, color in [
        (0.375, 0.610, NAVY_SOFT),
        (0.465, 0.645, NAVY_SOFT),
        (0.555, 0.545, AMBER),
    ]:
        ty = int(n * top)
        d.rounded_rectangle(
            [lx, ty, int(n * right), ty + bar_h],
            radius=bar_h // 2,
            fill=color,
        )

    # Small amber check/dot accent at the bottom of the sheet.
    dot = int(n * 0.024)
    cx, cy = int(n * 0.385), int(n * 0.700)
    d.ellipse([cx - dot, cy - dot, cx + dot, cy + dot], fill=AMBER)
    d.line(
        [(cx + dot * 2, cy), (int(n * 0.615), cy)],
        fill=NAVY_SOFT,
        width=bar_h,
    )

    return downsample(img, (size, size))


def wordmark(dark: bool) -> Image.Image:
    """Horizontal lockup: mark + 'ChillNote' wordmark."""
    w, h = 360, 72
    img = Image.new("RGBA", (w * S, h * S), (0, 0, 0, 0))

    # The canvas is supersampled, so paste a supersampled-sized mark into it.
    m = mark(64 * S)
    img.alpha_composite(m, (0, (h * S - m.height) // 2))

    color = LIGHT if dark else NAVY
    font = ImageFont.truetype(LATO, 46 * S)
    d = ImageDraw.Draw(img)
    d.text(
        (76 * S, h * S // 2),
        "ChillNote",
        font=font,
        fill=color,
        anchor="lm",
    )

    return downsample(img, (w, h))


def main() -> None:
    icon = mark(256)
    icon.save(HERE / "icon.png")

    wordmark(dark=True).save(HERE / "logo-dark.png")
    wordmark(dark=False).save(HERE / "logo-light.png")
    print("Wrote icon.png, logo-dark.png, logo-light.png")


if __name__ == "__main__":
    main()
