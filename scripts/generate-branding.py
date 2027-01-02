#!/usr/bin/env python3
"""Generate the shared music logo, UI icons, and project anime artwork.

Build-only prerequisites: Pillow and @resvg/resvg-js in .tools/branding.
No artwork, fonts, music, or executable code is downloaded by this script.
"""
from __future__ import annotations

from collections import deque
from dataclasses import dataclass
from pathlib import Path
import base64
import io
import json
import math
import subprocess

ROOT = Path(__file__).resolve().parents[1]
BRAND = ROOT / "shared" / "branding"
RES = ROOT / "apps" / "android" / "app" / "src" / "main" / "res"
WEB_PUBLIC = ROOT / "apps" / "web" / "public"

# Midnight Sky Blue / Pastel Aqua Anime palette (zero purple)
LAVENDER = "#56CCF2"
LAVENDER_BRIGHT = "#B3EEFF"
LAVENDER_DEEP = "#1D5E8A"
SAKURA = "#7CE8E0"
SAKURA_BRIGHT = "#C6FFF9"
NAVY = "#07111F"
WHITE = "#EDF6FF"


@dataclass
class Shape:
    path: str
    fill: str = "none"
    stroke: str = "none"
    width: float = 2.0

    def svg(self) -> str:
        return (
            f'<path d="{self.path}" fill="{self.fill}" stroke="{self.stroke}" '
            f'stroke-width="{self.width}" stroke-linecap="round" stroke-linejoin="round"/>'
        )

    def android(self) -> str:
        fill = "#00000000" if self.fill == "none" else self.fill
        stroke = "#00000000" if self.stroke == "none" else self.stroke
        return (
            f'    <path android:pathData="{self.path}" android:fillColor="{fill}" '
            f'android:strokeColor="{stroke}" android:strokeWidth="{self.width}" '
            'android:strokeLineCap="round" android:strokeLineJoin="round"/>'
        )


def ellipse(
    x: float, y: float, rx: float, ry: float, fill: str, stroke: str = "none", width: float = 2.0
) -> Shape:
    return Shape(
        f"M{x-rx},{y}a{rx},{ry} 0 1,0 {rx*2},0a{rx},{ry} 0 1,0 {-rx*2},0Z", fill, stroke, width
    )


def svg(shapes: list[Shape], w: int, h: int, extra: str = "", defs: str = "") -> str:
    defs_block = f"<defs>{defs}</defs>\n" if defs else ""
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">\n'
        + defs_block
        + "\n".join(s.svg() for s in shapes)
        + extra
        + "\n</svg>\n"
    )


def vector(
    shapes: list[Shape],
    w: int,
    h: int,
    dp_w: int | None = None,
    dp_h: int | None = None,
    group: str = "",
) -> str:
    return (
        '<vector xmlns:android="http://schemas.android.com/apk/res/android" '
        f'android:width="{dp_w or w}dp" android:height="{dp_h or h}dp" '
        f'android:viewportWidth="{w}" android:viewportHeight="{h}">\n'
        + group
        + "\n".join(s.android() for s in shapes)
        + ("\n</group>" if group else "")
        + "\n</vector>\n"
    )


def put(path: Path, data: str | bytes) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    if isinstance(data, bytes):
        path.write_bytes(data)
    else:
        path.write_text(data, encoding="utf-8", newline="\n")


def logo(color: str = LAVENDER, accent: str = SAKURA, mono: bool = False) -> list[Shape]:
    """Starry crescent vinyl arc with beamed music note (no headphones)."""
    if mono:
        return [
            Shape("M50,32A18,18 0 1,1 32,14", stroke=color, width=4.6),
            Shape("M27,41V22L41,19V37", stroke=color, width=3.8),
            Shape("M27,26.5L41,23.5", stroke=color, width=3.4),
            ellipse(23, 41.5, 5.2, 4.0, color),
            ellipse(37, 37.5, 5.2, 4.0, color),
            Shape("M46,11L47.8,15.2L52,17L47.8,18.8L46,23L44.2,18.8L40,17L44.2,15.2Z", fill=color),
        ]
    return [
        Shape("M51.5,33A20,20 0 1,1 31.5,13", stroke=LAVENDER_DEEP, width=7.2),
        Shape("M50.5,32.5A19.5,19.5 0 1,1 31,13", stroke=color, width=4.6),
        Shape("M44,32A12.5,12.5 0 0,1 31.5,44.5", stroke=LAVENDER_BRIGHT, width=1.4),
        Shape("M18.5,18.5A19,19 0 0,1 27,13.5", stroke=LAVENDER_BRIGHT, width=1.6),
        Shape("M26.5,42V22.5L41.5,19.2V38", stroke=LAVENDER_DEEP, width=6.2),
        Shape("M26.5,41.5V22L41.5,18.8V37.5", stroke=WHITE, width=3.8),
        Shape("M26.5,27L41.5,23.8", stroke=color, width=3.2),
        ellipse(22.2, 41.8, 5.4, 4.1, LAVENDER_DEEP),
        ellipse(22.2, 41.2, 5.0, 3.8, WHITE),
        ellipse(37.2, 37.8, 5.4, 4.1, LAVENDER_DEEP),
        ellipse(37.2, 37.2, 5.0, 3.8, color),
        Shape("M47,9.5L49.1,14.9L54.5,17L49.1,19.1L47,24.5L44.9,19.1L39.5,17L44.9,14.9Z", fill=accent),
        Shape("M47,12.5L48.1,15.9L51.5,17L48.1,18.1L47,21.5L45.9,18.1L42.5,17L45.9,15.9Z", fill=SAKURA_BRIGHT),
        Shape("M13.5,46L14.5,48.5L17,49.5L14.5,50.5L13.5,53L12.5,50.5L10,49.5L12.5,48.5Z", fill=SAKURA_BRIGHT),
    ]


def app_icon_svg() -> str:
    defs = (
        '<linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">'
        '<stop offset="0%" stop-color="#112A4A"/>'
        '<stop offset="55%" stop-color="#09182D"/>'
        '<stop offset="100%" stop-color="#0E2744"/>'
        "</linearGradient>"
        '<linearGradient id="rim" x1="0" y1="0" x2="1" y2="1">'
        '<stop offset="0%" stop-color="#56CCF2" stop-opacity="0.65"/>'
        '<stop offset="50%" stop-color="#213B5E" stop-opacity="0.4"/>'
        '<stop offset="100%" stop-color="#7CE8E0" stop-opacity="0.65"/>'
        "</linearGradient>"
        '<radialGradient id="glowSky" cx="30%" cy="28%" r="50%">'
        '<stop offset="0%" stop-color="#56CCF2" stop-opacity="0.34"/>'
        '<stop offset="100%" stop-color="#56CCF2" stop-opacity="0"/>'
        "</radialGradient>"
        '<radialGradient id="glowIce" cx="76%" cy="76%" r="50%">'
        '<stop offset="0%" stop-color="#7CE8E0" stop-opacity="0.28"/>'
        '<stop offset="100%" stop-color="#7CE8E0" stop-opacity="0"/>'
        "</radialGradient>"
    )
    extra = (
        '<rect width="256" height="256" rx="58" fill="#07111F"/>'
        '<rect x="10" y="10" width="236" height="236" rx="50" fill="url(#bg)"/>'
        '<rect x="10" y="10" width="236" height="236" rx="50" fill="url(#glowSky)"/>'
        '<rect x="10" y="10" width="236" height="236" rx="50" fill="url(#glowIce)"/>'
        '<rect x="11" y="11" width="234" height="234" rx="49" fill="none" stroke="url(#rim)" stroke-width="3"/>'
        '<path d="M196,42L199.5,51.5L209,55L199.5,58.5L196,68L192.5,58.5L183,55L192.5,51.5Z" fill="#B3EEFF" opacity="0.88"/>'
        '<path d="M56,192L58.5,198.5L65,201L58.5,203.5L56,210L53.5,203.5L47,201L53.5,198.5Z" fill="#C6FFF9" opacity="0.80"/>'
        '<g transform="translate(32 32) scale(3)">' + "".join(s.svg() for s in logo()) + "</g>"
    )
    return svg([], 256, 256, extra, defs=defs)


def save_webp_cover(source: Path, dest: Path, size: tuple[int, int], quality: int = 86) -> None:
    from PIL import Image, ImageOps

    im = Image.open(source).convert("RGB")
    im = ImageOps.fit(im, size, method=Image.Resampling.LANCZOS, centering=(0.5, 0.5))
    buf = io.BytesIO()
    im.save(buf, format="WEBP", quality=quality, method=6)
    put(dest, buf.getvalue())


def smoothstep(value: float) -> float:
    value = min(1.0, max(0.0, value))
    return value * value * (3.0 - 2.0 * value)


def cutout_sky_background(image, bg_rgb=(119, 200, 221), core_dist=34.0, feather_hi=58.0):
    """Border-seeded flood-fill cutout removing only exterior uniform sky pixels."""
    from PIL import Image

    rgba = image.convert("RGBA")
    w, h = rgba.size
    px = rgba.load()

    def dist(x: int, y: int) -> float:
        r, g, b, _ = px[x, y]
        return math.sqrt((r - bg_rgb[0]) ** 2 + (g - bg_rgb[1]) ** 2 + (b - bg_rgb[2]) ** 2)

    visited = [[False] * w for _ in range(h)]
    exterior = [[False] * w for _ in range(h)]
    q: deque[tuple[int, int]] = deque()

    for x in range(w):
        for y in (0, h - 1):
            if not visited[y][x] and dist(x, y) <= core_dist:
                visited[y][x] = True
                exterior[y][x] = True
                q.append((x, y))
    for y in range(h):
        for x in (0, w - 1):
            if not visited[y][x] and dist(x, y) <= core_dist:
                visited[y][x] = True
                exterior[y][x] = True
                q.append((x, y))

    while q:
        cx, cy = q.popleft()
        for nx, ny in ((cx - 1, cy), (cx + 1, cy), (cx, cy - 1), (cx, cy + 1)):
            if 0 <= nx < w and 0 <= ny < h and not visited[ny][nx]:
                visited[ny][nx] = True
                if dist(nx, ny) <= core_dist:
                    exterior[ny][nx] = True
                    q.append((nx, ny))

    # Build soft alpha around exterior edge pixels only (preserves interior hair/eyes/tie 100%).
    out = Image.new("RGBA", (w, h))
    opx = out.load()
    for y in range(h):
        for x in range(w):
            r, g, b, a = px[x, y]
            if exterior[y][x]:
                opx[x, y] = (r, g, b, 0)
            else:
                touches_ext = any(
                    0 <= nx < w and 0 <= ny < h and exterior[ny][nx]
                    for nx, ny in ((x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1))
                )
                if touches_ext:
                    d = dist(x, y)
                    if d < feather_hi:
                        frac = smoothstep((d - core_dist * 0.5) / max(1.0, feather_hi - core_dist * 0.5))
                        opx[x, y] = (r, g, b, round(255 * frac))
                    else:
                        opx[x, y] = (r, g, b, a)
                else:
                    opx[x, y] = (r, g, b, a)
    return out


def make_radial_glow(size: tuple[int, int], center: tuple[float, float], radius: float, color: tuple[int, int, int], peak_alpha: int):
    from PIL import Image

    w, h = size
    cx, cy = center
    glow = Image.new("RGBA", (w, h))
    data = []
    for y in range(h):
        dy = y - cy
        for x in range(w):
            dx = x - cx
            d = math.sqrt(dx * dx + dy * dy) / max(1.0, radius)
            a = round(peak_alpha * (1.0 - smoothstep(d)))
            data.append((color[0], color[1], color[2], a))
    glow.putdata(data)
    return glow


def build_artwork() -> bytes:
    """Process original 16:9 cool/edgy electric-blue anime illustration into all platform assets."""
    from PIL import Image, ImageOps

    source_dir = BRAND / "source"
    hero_src = source_dir / "miku-hero.jpg"
    raw = Image.open(hero_src).convert("RGBA")
    rw, rh = raw.size

    # 1. Banner portrait (640x480) cropped from the right 58% with smooth left+bottom feather.
    banner_crop = raw.crop((round(rw * 0.42), 0, rw, rh))
    banner_art = ImageOps.fit(
        banner_crop, (640, 480), method=Image.Resampling.LANCZOS, centering=(0.55, 0.22)
    )
    alpha = Image.new("L", banner_art.size)
    horizontal = [smoothstep(x / (banner_art.width * 0.26)) for x in range(banner_art.width)]
    vertical = [
        smoothstep((banner_art.height - 1 - y) / (banner_art.height * 0.16))
        for y in range(banner_art.height)
    ]
    alpha.putdata(
        [
            round(255 * horizontal[x] * vertical[y])
            for y in range(banner_art.height)
            for x in range(banner_art.width)
        ]
    )
    banner_art.putalpha(alpha)
    png_buf = io.BytesIO()
    banner_art.save(png_buf, format="PNG", optimize=True)
    webp_buf = io.BytesIO()
    banner_art.save(webp_buf, format="WEBP", quality=92, method=6)
    put(BRAND / "miku-art.png", png_buf.getvalue())
    put(RES / "drawable-nodpi" / "miku_art.webp", webp_buf.getvalue())

    # 2. Square close-up cover centered on the character on the right half.
    sq_size = round(rh * 0.90)
    sq_cx = round(rw * 0.72)
    left = max(0, min(rw - sq_size, sq_cx - sq_size // 2))
    top = round(rh * 0.03)
    square_src = raw.crop((left, top, left + sq_size, top + sq_size)).convert("RGB")

    def save_sq(dim: int) -> bytes:
        im = square_src.resize((dim, dim), Image.Resampling.LANCZOS)
        buf = io.BytesIO()
        im.save(buf, format="WEBP", quality=90, method=6)
        return buf.getvalue()

    web_art = WEB_PUBLIC / "art"
    put(RES / "drawable-nodpi" / "miku_cover.webp", save_sq(512))
    put(web_art / "miku.webp", save_sq(560))

    # 3. Full-bleed Web hero (1280x720).
    hero_web = raw.convert("RGB").resize((1280, 720), Image.Resampling.LANCZOS)
    hero_buf = io.BytesIO()
    hero_web.save(hero_buf, format="WEBP", quality=90, method=6)
    put(web_art / "hero.webp", hero_buf.getvalue())

    # 4. Keep the 6 night anime scene covers for mixes/tracks.
    covers = {
        "city.webp": source_dir / "city.jpg",
        "bloom.webp": source_dir / "bloom.jpg",
        "mountains.webp": source_dir / "mountains.jpg",
        "ocean.webp": source_dir / "ocean.jpg",
        "sunset.webp": source_dir / "sunset.jpg",
        "sky.webp": source_dir / "sky.jpg",
    }
    for name, src in covers.items():
        save_webp_cover(src, web_art / name, (560, 560), quality=86)

    credits = {
        "hero.webp": {
            "source": "Original generated cool/edgy electric-blue anime artwork (Miku Music)",
            "sourceFile": "shared/branding/source/miku-hero.jpg",
        },
        "miku.webp": {
            "source": "Original generated cool/edgy electric-blue anime artwork (Miku Music)",
            "sourceFile": "shared/branding/source/miku-hero.jpg",
        },
        **{
            name: {
                "source": "Original generated anime night scene artwork (Miku Music)",
                "sourceFile": f"shared/branding/source/{src.name}",
            }
            for name, src in covers.items()
        },
    }
    put(web_art / "credits.json", json.dumps(credits, indent=2, ensure_ascii=False) + "\n")
    # Native cards share stable square artwork, without runtime image downloads.
    for name in ("city", "ocean", "bloom", "mountains", "sky", "sunset", "miku"):
        square = ImageOps.fit(
            Image.open(web_art / f"{name}.webp").convert("RGB"),
            (320, 320), method=Image.Resampling.LANCZOS,
        )
        native_png = io.BytesIO()
        square.save(native_png, format="PNG", optimize=True)
        put(BRAND / "covers" / f"{name}.png", native_png.getvalue())
        native_webp = io.BytesIO()
        square.save(native_webp, format="WEBP", quality=84, method=6)
        put(RES / "drawable-nodpi" / f"cover_{name}.webp", native_webp.getvalue())
    return png_buf.getvalue()


# Crisp, optically balanced 24x24 icon set shared across Windows, Android, and Web.
ICON_PATHS: dict[str, list[str]] = {
    "home": ["M3,10L12,3L21,10V21H15V14H9V21H3Z"],
    "heart": ["M20.8,4.6A5.5,5.5 0 0,0 13,4.6L12,5.7L10.9,4.6A5.5,5.5 0 0,0 3.1,12.4L12,21L20.8,12.4A5.5,5.5 0 0,0 20.8,4.6Z"],
    "heart_filled": ["M20.8,4.6A5.5,5.5 0 0,0 13,4.6L12,5.7L10.9,4.6A5.5,5.5 0 0,0 3.1,12.4L12,21L20.8,12.4A5.5,5.5 0 0,0 20.8,4.6Z"],
    "collapse": ["M4,4H20V20H4Z", "M9,4V20M16,9L13,12L16,15"],
    "expand": ["M4,4H20V20H4Z", "M9,4V20M13,9L16,12L13,15"],
    "lyrics": ["M4,3H20V17H9L4,21Z", "M8,7H16M8,11H14"],
    "device": ["M3,4H17V15H3Z", "M7,19H13M10,15V19M19,10H23V21H16V17"],
    "pin": ["M9,3H15M10,3V9L6,13V15H18V13L14,9V3M12,15V22"],
    "forward": ["M9,5L16,12L9,19"],
    "library": ["M4,4.5H8.5V19.5H4Z", "M11.2,4.5H15.2V19.5H11.2Z", "M18,5.5L21,19"],
    "offline": ["M12,3.5V14.5M7.5,10.5L12,15L16.5,10.5", "M4.5,16.5V19C4.5,19.8 5.2,20.5 6,20.5H18C18.8,20.5 19.5,19.8 19.5,19V16.5"],
    "download": ["M12,3.5V14.5M7.5,10.5L12,15L16.5,10.5", "M4.5,16.5V19C4.5,19.8 5.2,20.5 6,20.5H18C18.8,20.5 19.5,19.8 19.5,19V16.5"],
    "upload": ["M12,15.5V4M7.5,8.5L12,4L16.5,8.5", "M4.5,16.5V19C4.5,19.8 5.2,20.5 6,20.5H18C18.8,20.5 19.5,19.8 19.5,19V16.5"],
    "queue": ["M4,6H19M4,11H19M4,16H11.5", "M15.5,14.5L21,17.5L15.5,20.5Z"],
    "playlist": ["M4,6H19M4,11H19M4,16H11.5", "M17.5,13.5V20.5M14,17H21"],
    "settings": [
        "M12,8.5A3.5,3.5 0 1,1 8.5,12A3.5,3.5 0 0,1 12,8.5Z",
        "M19.4,15A1.7,1.7 0 0,0 19.7,16.8L19.8,16.9A2,2 0 1,1 17,19.7L16.9,19.6A1.7,1.7 0 0,0 15.1,19.3A1.7,1.7 0 0,0 14,20.8V21A2,2 0 1,1 10,21V20.8A1.7,1.7 0 0,0 8.9,19.3A1.7,1.7 0 0,0 7.1,19.6L7,19.7A2,2 0 1,1 4.2,16.9L4.3,16.8A1.7,1.7 0 0,0 4.6,15A1.7,1.7 0 0,0 3.1,14H3A2,2 0 1,1 3,10H3.2A1.7,1.7 0 0,0 4.7,8.9A1.7,1.7 0 0,0 4.4,7.1L4.3,7A2,2 0 1,1 7.1,4.2L7.2,4.3A1.7,1.7 0 0,0 9,4.6H9.1A1.7,1.7 0 0,0 10.1,3.1V3A2,2 0 1,1 14.1,3V3.2A1.7,1.7 0 0,0 15.1,4.7A1.7,1.7 0 0,0 16.9,4.4L17,4.3A2,2 0 1,1 19.8,7.1L19.7,7.2A1.7,1.7 0 0,0 19.4,9V9.1A1.7,1.7 0 0,0 20.9,10.1H21A2,2 0 1,1 21,14.1H20.8A1.7,1.7 0 0,0 19.4,15Z",
    ],
    "add": ["M12,5V19M5,12H19"],
    "search": ["M16.5,10.5A6,6 0 1,1 4.5,10.5A6,6 0 1,1 16.5,10.5Z", "M15,15L20,20"],
    "more": ["M12,5V5.1M12,12V12.1M12,19V19.1"],
    "play": ["M7.5,5.2C7.5,4.3 8.5,3.8 9.2,4.3L19.3,11.1C19.9,11.5 19.9,12.5 19.3,12.9L9.2,19.7C8.5,20.2 7.5,19.7 7.5,18.8Z"],
    "pause": ["M7,4.8H10.2C10.7,4.8 11,5.1 11,5.6V18.4C11,18.9 10.7,19.2 10.2,19.2H7C6.5,19.2 6.2,18.9 6.2,18.4V5.6C6.2,5.1 6.5,4.8 7,4.8ZM13.8,4.8H17C17.5,4.8 17.8,5.1 17.8,5.6V18.4C17.8,18.9 17.5,19.2 17,19.2H13.8C13.3,19.2 13,18.9 13,18.4V5.6C13,5.1 13.3,4.8 13.8,4.8Z"],
    "previous": ["M5.5,5.5H8V18.5H5.5Z", "M18.5,5.8L9.2,12L18.5,18.2Z"],
    "next": ["M16,5.5H18.5V18.5H16Z", "M5.5,5.8L14.8,12L5.5,18.2Z"],
    "shuffle": ["M3.5,6.5H6.5C10.5,6.5 13.5,17.5 17.5,17.5H20.5M18,15L20.8,17.5L18,20", "M3.5,17.5H6.5C8.5,17.5 10.2,15 11.8,12.3M13.5,9.5C14.7,7.6 16,6.5 17.5,6.5H20.5M18,4L20.8,6.5L18,9"],
    "repeat": ["M4,10V8.5C4,6.6 5.6,5 7.5,5H19.5M16.8,2.5L19.8,5L16.8,7.5", "M20,14V15.5C20,17.4 18.4,19 16.5,19H4.5M7.2,16.5L4.2,19L7.2,21.5"],
    "repeat_one": ["M4,10V8.5C4,6.6 5.6,5 7.5,5H19.5M16.8,2.5L19.8,5L16.8,7.5", "M20,14V15.5C20,17.4 18.4,19 16.5,19H4.5M7.2,16.5L4.2,19L7.2,21.5", "M11.2,10.2L12.6,9.2V14.8"],
    "volume": ["M3.5,9.5H7.2L12,5.5V18.5L7.2,14.5H3.5Z", "M15.8,8.8C17.4,10.5 17.4,13.5 15.8,15.2", "M18.6,6C21.6,9.2 21.6,14.8 18.6,18"],
    "close": ["M6.5,6.5L17.5,17.5M17.5,6.5L6.5,17.5"],
    "arrow_up": ["M12,19.5V4.5M6.5,10L12,4.5L17.5,10"],
    "arrow_down": ["M12,4.5V19.5M6.5,14L12,19.5L17.5,14"],
    "youtube": ["M4.5,5.5H19.5C21,5.5 22,6.5 22,8V16C22,17.5 21,18.5 19.5,18.5H4.5C3,18.5 2,17.5 2,16V8C2,6.5 3,5.5 4.5,5.5Z", "M10,9.2L15.2,12L10,14.8Z"],
    "folder": ["M3.5,6.5C3.5,5.7 4.2,5 5,5H9.2L11.2,7.5H19C19.8,7.5 20.5,8.2 20.5,9V17.5C20.5,18.3 19.8,19 19,19H5C4.2,19 3.5,18.3 3.5,17.5Z"],
    "headphones": ["M4,14V11.5C4,7.1 7.6,3.5 12,3.5S20,7.1 20,11.5V14", "M4,13H6.8V19.5H5.5C4.1,19.5 3,18.4 3,17V14.5C3,13.7 3.4,13 4,13Z", "M20,13H17.2V19.5H18.5C19.9,19.5 21,18.4 21,17V14.5C21,13.7 20.6,13 20,13Z"],
    "check": ["M5,12.5L9.8,17.3L19.5,6.8"],
    "chevron_right": ["M9.5,5.5L15.5,12L9.5,18.5"],
    "music": ["M9,17.5V5.5L19,3.5V15.5", "M9,17.5A2.8,2.8 0 1,1 3.4,17.5A2.8,2.8 0 1,1 9,17.5Z", "M19,15.5A2.8,2.8 0 1,1 13.4,15.5A2.8,2.8 0 1,1 19,15.5Z"],
    "back": ["M19.5,12H4.5M10.5,6L4.5,12L10.5,18"],
    "edit": ["M4.5,16.5L15.2,5.8L18.2,8.8L7.5,19.5H4.5Z", "M13.5,7.5L16.5,10.5"],
    "trash": ["M4,6.5H20M9,6.5V4H15V6.5M6.5,6.5L7.5,19.5C7.6,20.1 8.1,20.5 8.7,20.5H15.3C15.9,20.5 16.4,20.1 16.5,19.5L17.5,6.5M10,10.5V16.5M14,10.5V16.5"],
    "link": ["M9.2,14.8L14.8,9.2", "M8,11L5.8,13.2C3.8,15.2 3.8,18.2 5.8,20.2C7.8,22.2 10.8,22.2 12.8,20.2L15,18", "M16,13L18.2,10.8C20.2,8.8 20.2,5.8 18.2,3.8C16.2,1.8 13.2,1.8 11.2,3.8L9,6"],
    "warning": ["M12,3.5L21,19.5H3Z", "M12,9.5V13.8M12,16.8V17"],
}


def rasterize(svg_file: Path, sizes: list[int]) -> dict[int, bytes]:
    js = r"""
const fs = require('fs');
const {Resvg} = require(process.argv[1]);
const source = fs.readFileSync(process.argv[2], 'utf8');
const sizes = JSON.parse(process.argv[3]);
const result = {};
for (const size of sizes) result[size] = new Resvg(source, {fitTo:{mode:'width',value:size}}).render().asPng().toString('base64');
process.stdout.write(JSON.stringify(result));
"""
    module = ROOT / ".tools" / "branding" / "node_modules" / "@resvg" / "resvg-js"
    result = subprocess.run(
        ["node", "-e", js, str(module), str(svg_file), json.dumps(sizes)],
        check=True,
        capture_output=True,
        text=True,
    )
    return {int(k): base64.b64decode(v) for k, v in json.loads(result.stdout).items()}


def main() -> None:
    from PIL import Image

    put(BRAND / "logo.svg", svg(logo(), 64, 64))
    put(BRAND / "logo-white.svg", svg(logo("#FFFFFF", "#FFFFFF", mono=True), 64, 64))
    wordmark = (
        '<g transform="translate(0 2)">'
        + "".join(x.svg() for x in logo())
        + "</g>"
        '<text x="80" y="34" fill="#EDF6FF" font-family="Segoe UI, sans-serif" '
        'font-size="35" font-weight="700" letter-spacing="-1.3">miku</text>'
        '<text x="82" y="55" fill="#56CCF2" font-family="Segoe UI, sans-serif" '
        'font-size="10" font-weight="700" letter-spacing="5">MUSIC</text>'
    )
    put(BRAND / "wordmark.svg", svg([], 190, 68, wordmark))

    art_png = build_artwork()

    put(RES / "drawable" / "brand_logo.xml", vector(logo(), 64, 64))
    put(
        RES / "drawable" / "ic_music_notification.xml",
        vector(logo("#FFFFFF", "#FFFFFF", mono=True), 64, 64, 24, 24),
    )

    for name, paths in ICON_PATHS.items():
        shapes = [Shape(d, "none", WHITE, 1.9) for d in paths]
        if name in {"play", "previous", "next", "pause", "heart_filled"}:
            shapes = [Shape(d, WHITE) for d in paths]
        elif name == "more":
            shapes = [ellipse(12, y, 1.6, 1.6, WHITE) for y in (5, 12, 19)]
        put(BRAND / "icons" / f"{name}.svg", svg(shapes, 24, 24))
        put(RES / "drawable" / f"ic_{name}.xml", vector(shapes, 24, 24))

    put(BRAND / "app-icon.svg", app_icon_svg())
    put(WEB_PUBLIC / "favicon.svg", app_icon_svg())

    raster = rasterize(
        BRAND / "app-icon.svg", [16, 24, 32, 48, 64, 72, 96, 128, 144, 192, 256, 512]
    )
    put(BRAND / "app-icon.png", raster[256])
    put(WEB_PUBLIC / "icons" / "app-192.png", raster[192])
    put(WEB_PUBLIC / "icons" / "app-512.png", raster[512])

    icon = Image.open(io.BytesIO(raster[256])).convert("RGBA")
    out = io.BytesIO()
    icon.save(out, format="ICO", sizes=[(s, s) for s in (16, 24, 32, 48, 64, 128, 256)])
    put(BRAND / "app.ico", out.getvalue())

    tray = rasterize(BRAND / "logo.svg", [32])[32]
    put(BRAND / "tray.png", tray)
    put(BRAND / "tray.rgba", Image.open(io.BytesIO(tray)).convert("RGBA").tobytes())

    for qualifier, size in [
        ("mdpi", 48),
        ("hdpi", 72),
        ("xhdpi", 96),
        ("xxhdpi", 144),
        ("xxxhdpi", 192),
    ]:
        put(RES / f"mipmap-{qualifier}" / "ic_launcher.png", raster[size])
        put(RES / f"mipmap-{qualifier}" / "ic_launcher_round.png", raster[size])

    put(
        RES / "drawable" / "ic_launcher_background.xml",
        vector([Shape("M0,0H108V108H0Z", NAVY)], 108, 108),
    )
    group = '    <group android:translateX="22" android:translateY="22">\n'
    put(RES / "drawable" / "ic_launcher_foreground.xml", vector(logo(), 108, 108, group=group))
    put(
        RES / "drawable" / "ic_launcher_monochrome.xml",
        vector(logo("#FFFFFF", "#FFFFFF", mono=True), 108, 108, group=group),
    )
    for api in (26, 33):
        adaptive = (
            '<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">\n'
            '    <background android:drawable="@drawable/ic_launcher_background"/>\n'
            '    <foreground android:drawable="@drawable/ic_launcher_foreground"/>\n'
            + ('    <monochrome android:drawable="@drawable/ic_launcher_monochrome"/>\n' if api >= 33 else "")
            + "</adaptive-icon>\n"
        )
        for name in ("ic_launcher", "ic_launcher_round"):
            put(RES / f"mipmap-anydpi-v{api}" / f"{name}.xml", adaptive)

    art_data = base64.b64encode(art_png).decode("ascii")
    art_markup = (
        '<defs><clipPath id="card"><rect x="32" y="32" width="936" height="536" rx="30"/></clipPath></defs>'
        f'<image x="356" y="88" width="640" height="480" clip-path="url(#card)" '
        f'href="data:image/png;base64,{art_data}"/>'
    )
    preview = (
        '<rect width="1000" height="600" fill="#07111F"/>'
        '<rect x="32" y="32" width="936" height="536" rx="30" fill="#0E1C30" stroke="#213B5E" stroke-width="2"/>'
        '<g transform="translate(72 80) scale(1.2)">'
        + "".join(s.svg() for s in logo())
        + "</g>"
        '<text x="73" y="228" fill="#EDF6FF" font-family="Segoe UI,sans-serif" font-size="54" font-weight="700">miku music</text>'
        '<text x="75" y="267" fill="#8EA9C9" font-family="Segoe UI,sans-serif" font-size="19">Nhạc của bạn. Thế giới của bạn.</text>'
        '<path d="M76 303H205" stroke="#56CCF2" stroke-width="5" stroke-linecap="round"/>'
        '<path d="M220 303H250" stroke="#7CE8E0" stroke-width="5" stroke-linecap="round"/>'
        + art_markup
    )
    put(BRAND / "brand-preview.svg", svg([], 1000, 600, preview))
    put(BRAND / "brand-preview.png", rasterize(BRAND / "brand-preview.svg", [1000])[1000])

    packaged_shared = sum(
        p.stat().st_size
        for p in BRAND.rglob("*")
        if p.is_file() and "source" not in p.parts and not p.name.startswith("brand-preview")
    )
    print(
        f"Generated {len(ICON_PATHS)} shared icons, Midnight Sky Blue logo, pastel Miku art & Web covers; "
        f"shared payload {packaged_shared:,} bytes"
    )


if __name__ == "__main__":
    main()
