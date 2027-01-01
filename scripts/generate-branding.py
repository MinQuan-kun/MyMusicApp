#!/usr/bin/env python3
"""Generate shared logo, icons and portrait assets for Android and Windows.

Build-only prerequisites: Pillow and @resvg/resvg-js in .tools/branding.
No artwork, fonts, music, or executable code is downloaded by this script.
"""
from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path
import io
import json
import subprocess

ROOT = Path(__file__).resolve().parents[1]
BRAND = ROOT / "shared" / "branding"
RES = ROOT / "apps" / "android" / "app" / "src" / "main" / "res"
MINT = "#52E0CE"
PINK = "#F26BAA"
NAVY = "#0B1420"
INK = "#102532"
WHITE = "#EAF7F7"


@dataclass
class Shape:
    path: str
    fill: str = "none"
    stroke: str = "none"
    width: float = 2

    def svg(self) -> str:
        return (f'<path d="{self.path}" fill="{self.fill}" stroke="{self.stroke}" '
                f'stroke-width="{self.width}" stroke-linecap="round" stroke-linejoin="round"/>')

    def android(self) -> str:
        fill = "#00000000" if self.fill == "none" else self.fill
        stroke = "#00000000" if self.stroke == "none" else self.stroke
        return (f'    <path android:pathData="{self.path}" android:fillColor="{fill}" '
                f'android:strokeColor="{stroke}" android:strokeWidth="{self.width}" '
                'android:strokeLineCap="round" android:strokeLineJoin="round"/>')


def ellipse(x: float, y: float, rx: float, ry: float, fill: str,
            stroke: str = "none", width: float = 2) -> Shape:
    return Shape(f"M{x-rx},{y}a{rx},{ry} 0 1,0 {rx*2},0a{rx},{ry} 0 1,0 {-rx*2},0Z", fill, stroke, width)


def svg(shapes: list[Shape], w: int, h: int, extra: str = "") -> str:
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">\n'
            + "\n".join(s.svg() for s in shapes) + extra + "\n</svg>\n")


def vector(shapes: list[Shape], w: int, h: int, dp_w: int | None = None,
           dp_h: int | None = None, group: str = "") -> str:
    return ('<vector xmlns:android="http://schemas.android.com/apk/res/android" '
            f'android:width="{dp_w or w}dp" android:height="{dp_h or h}dp" '
            f'android:viewportWidth="{w}" android:viewportHeight="{h}">\n'
            + group + "\n".join(s.android() for s in shapes)
            + ("\n</group>" if group else "") + "\n</vector>\n")


def put(path: Path, data: str | bytes) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    if isinstance(data, bytes):
        path.write_bytes(data)
    else:
        path.write_text(data, encoding="utf-8", newline="\n")


def logo(color: str = MINT, accent: str = PINK) -> list[Shape]:
    """A compact headphone mark with a small two-beat sound signature."""
    return [
        Shape("M13,35V29C13,18.5 21.5,10 32,10S51,18.5 51,29V35", stroke=color, width=6),
        Shape("M12,30H16C18.8,30 21,32.2 21,35V46C21,48.8 18.8,51 16,51H13C8.6,51 6,47.5 6,43V38C6,33.5 8.6,30 12,30Z", color),
        Shape("M52,30H48C45.2,30 43,32.2 43,35V46C43,48.8 45.2,51 48,51H51C55.4,51 58,47.5 58,43V38C58,33.5 55.4,30 52,30Z", color),
        Shape("M28,36V43M36,32V47", stroke=accent, width=4),
    ]


def portrait() -> bytes:
    """Crop-derived artwork supplied by the user, with only edge opacity changed."""
    from PIL import Image
    source = BRAND / "source" / "miku-portrait.png"
    image = Image.open(source).convert("RGBA").resize((540, 432), Image.Resampling.LANCZOS)
    alpha = Image.new("L", image.size)

    def smoothstep(value: float) -> float:
        value = min(1.0, max(0.0, value))
        return value * value * (3.0 - 2.0 * value)

    # Keep the face opaque. Fade the empty left edge and the cropped lower body.
    horizontal = [smoothstep(x / (image.width * 0.3)) for x in range(image.width)]
    vertical = [smoothstep((image.height - 1 - y) / (image.height * 0.219))
                for y in range(image.height)]
    alpha.putdata([round(255 * horizontal[x] * vertical[y])
                   for y in range(image.height) for x in range(image.width)])
    image.putalpha(alpha)
    png = io.BytesIO()
    image.save(png, format="PNG", optimize=True)
    webp = io.BytesIO()
    image.save(webp, format="WEBP", quality=91, method=6)
    put(BRAND / "miku-art.png", png.getvalue())
    put(RES / "drawable-nodpi" / "miku_art.webp", webp.getvalue())
    # Retire the previous generated vector resource so Android has one artwork.
    (BRAND / "miku-art.svg").unlink(missing_ok=True)
    (RES / "drawable" / "miku_art.xml").unlink(missing_ok=True)
    return png.getvalue()


ICON_PATHS: dict[str, list[str]] = {
    "library": ["M4,4H9V20H4Z", "M12,4H16V20H12Z", "M19,5L22,19"],
    "offline": ["M12,3V15M7,10L12,15L17,10", "M4,16V20H20V16"],
    "download": ["M12,3V15M7,10L12,15L17,10", "M4,16V20H20V16"],
    "upload": ["M12,16V4M7,9L12,4L17,9", "M4,16V20H20V16"],
    "queue": ["M4,5H20M4,10H20M4,15H12M4,20H12", "M17,15L22,18L17,21Z"],
    "playlist": ["M4,5H20M4,10H20M4,15H12", "M18,13V21M14,17H22"],
    "settings": ["M9,3H15L16,6L19,7L21,10V14L18,16L17,19L14,21H10L8,18L5,17L3,14V10L6,8L7,5Z", "M16,12A4,4 0 1,1 8,12A4,4 0 1,1 16,12Z"],
    "add": ["M12,5V19M5,12H19"],
    "search": ["M17,10A7,7 0 1,1 3,10A7,7 0 1,1 17,10Z", "M15,15L21,21"],
    "more": ["M12,4V5M12,11V12M12,18V19"],
    "play": ["M8,4.8C8,4.2 8.6,3.9 9.1,4.2L20,11.3C20.5,11.6 20.5,12.4 20,12.7L9.1,19.8C8.6,20.1 8,19.8 8,19.2Z"],
    "pause": ["M8,5V19M16,5V19"],
    "previous": ["M4,5H7V19H4Z", "M19,5L8,12L19,19Z"],
    "next": ["M17,5H20V19H17Z", "M5,5L16,12L5,19Z"],
    "shuffle": ["M3,6H6C10,6 14,18 18,18H21M18,15L21,18L18,21", "M3,18H6C10,18 14,6 18,6H21M18,3L21,6L18,9"],
    "repeat": ["M4,9V8C4,6 6,5 8,5H20M17,2L20,5L17,8", "M20,15V16C20,18 18,19 16,19H4M7,16L4,19L7,22"],
    "repeat_one": ["M4,9V8C4,6 6,5 8,5H20M17,2L20,5L17,8", "M20,15V16C20,18 18,19 16,19H4M7,16L4,19L7,22", "M11,10L13,9V15"],
    "volume": ["M3,9H7L12,5V19L7,15H3Z", "M16,8C19,10 19,14 16,16M19,5C24,9 24,15 19,19"],
    "close": ["M6,6L18,18M18,6L6,18"],
    "arrow_up": ["M12,20V4M5,11L12,4L19,11"],
    "arrow_down": ["M12,4V20M5,13L12,20L19,13"],
    "youtube": ["M4,5H20C21,5 22,6 22,8V16C22,18 21,19 20,19H4C3,19 2,18 2,16V8C2,6 3,5 4,5Z", "M10,9L15,12L10,15Z"],
    "folder": ["M3,6V20H21V8H11L9,4H3Z"],
    "headphones": ["M4,14V11C4,1 20,1 20,11V14", "M4,12H7V20H4C2,20 2,12 4,12Z", "M20,12H17V20H20C22,20 22,12 20,12Z"],
    "check": ["M5,12L10,17L20,6"],
    "chevron_right": ["M9,5L16,12L9,19"],
    "music": ["M9,18V5L20,3V16", "M3,18A3,3 0 1,0 9,18A3,3 0 1,0 3,18Z", "M14,16A3,3 0 1,0 20,16A3,3 0 1,0 14,16Z"],
    "back": ["M20,12H4M11,5L4,12L11,19"],
    "edit": ["M4,16L15,5L19,9L8,20H4Z", "M15,5L17,3L21,7L19,9"],
    "trash": ["M3,6H21M8,6V3H16V6M6,6L7,21H17L18,6M10,10V17M14,10V17"],
    "link": ["M9,15L15,9", "M8,11L5,14C1,18 6,23 10,19L13,16", "M11,8L14,5C18,1 23,6 19,10L16,13"],
    "warning": ["M12,3L22,21H2Z", "M12,9V14M12,17V18"],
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
    result = subprocess.run(["node", "-e", js, str(module), str(svg_file), json.dumps(sizes)],
                            check=True, capture_output=True, text=True)
    import base64
    return {int(k): base64.b64decode(v) for k, v in json.loads(result.stdout).items()}


def main() -> None:
    from PIL import Image
    put(BRAND / "logo.svg", svg(logo(), 64, 64))
    put(BRAND / "logo-white.svg", svg(logo("#FFFFFF", "#FFFFFF"), 64, 64))
    wordmark = ('<g transform="translate(0 2)">' + "".join(x.svg() for x in logo()) + '</g>'
                '<text x="80" y="34" fill="#EAF7F7" font-family="Segoe UI, sans-serif" '
                'font-size="35" font-weight="700" letter-spacing="-1.3">miku</text>'
                '<text x="82" y="55" fill="#88A9B4" font-family="Segoe UI, sans-serif" '
                'font-size="10" font-weight="600" letter-spacing="5">MUSIC</text>')
    put(BRAND / "wordmark.svg", svg([], 190, 68, wordmark))
    art_png = portrait()
    put(RES / "drawable" / "brand_logo.xml", vector(logo(), 64, 64))
    put(RES / "drawable" / "ic_music_notification.xml", vector(logo("#FFFFFF", "#FFFFFF"), 64, 64, 24, 24))
    for name, paths in ICON_PATHS.items():
        shapes = [Shape(d, "none", WHITE, 2) for d in paths]
        if name in {"play", "previous", "next"}:
            shapes = [Shape(d, WHITE) for d in paths]
        elif name == "pause":
            shapes = [Shape("M7,5H10V19H7ZM14,5H17V19H14Z", WHITE)]
        elif name == "more":
            shapes = [ellipse(12, y, 1.5, 1.5, WHITE) for y in (5, 12, 19)]
        put(BRAND / "icons" / f"{name}.svg", svg(shapes, 24, 24))
        put(RES / "drawable" / f"ic_{name}.xml", vector(shapes, 24, 24))
    icon_extra = ('<rect width="256" height="256" rx="58" fill="#0B1420"/>'
                  '<rect x="12" y="12" width="232" height="232" rx="49" fill="#142C38"/>'
                  '<g transform="translate(32 32) scale(3)">' + "".join(s.svg() for s in logo()) + '</g>')
    put(BRAND / "app-icon.svg", svg([], 256, 256, icon_extra))
    raster = rasterize(BRAND / "app-icon.svg", [16, 24, 32, 48, 64, 72, 96, 128, 144, 192, 256])
    put(BRAND / "app-icon.png", raster[256])
    icon = Image.open(io.BytesIO(raster[256])).convert("RGBA")
    out = io.BytesIO()
    icon.save(out, format="ICO", sizes=[(s, s) for s in (16, 24, 32, 48, 64, 128, 256)])
    put(BRAND / "app.ico", out.getvalue())
    # Transparent tray artwork remains recognizable at Windows' 16/32px taskbar scales.
    tray = rasterize(BRAND / "logo.svg", [32])[32]
    put(BRAND / "tray.png", tray)
    put(BRAND / "tray.rgba", Image.open(io.BytesIO(tray)).convert("RGBA").tobytes())
    for qualifier, size in [("mdpi", 48), ("hdpi", 72), ("xhdpi", 96), ("xxhdpi", 144), ("xxxhdpi", 192)]:
        put(RES / f"mipmap-{qualifier}" / "ic_launcher.png", raster[size])
        put(RES / f"mipmap-{qualifier}" / "ic_launcher_round.png", raster[size])
    put(RES / "drawable" / "ic_launcher_background.xml", vector([Shape("M0,0H108V108H0Z", NAVY)], 108, 108))
    group = '    <group android:translateX="22" android:translateY="22">\n'
    put(RES / "drawable" / "ic_launcher_foreground.xml", vector(logo(), 108, 108, group=group))
    put(RES / "drawable" / "ic_launcher_monochrome.xml", vector(logo("#FFFFFF", "#FFFFFF"), 108, 108, group=group))
    for api in (26, 33):
        adaptive = ('<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">\n'
                    '    <background android:drawable="@drawable/ic_launcher_background"/>\n'
                    '    <foreground android:drawable="@drawable/ic_launcher_foreground"/>\n'
                    + ('    <monochrome android:drawable="@drawable/ic_launcher_monochrome"/>\n' if api >= 33 else '')
                    + '</adaptive-icon>\n')
        for name in ("ic_launcher", "ic_launcher_round"):
            put(RES / f"mipmap-anydpi-v{api}" / f"{name}.xml", adaptive)
    # Embed the local portrait in the standalone preview, outside either app bundle.
    import base64
    art_data = base64.b64encode(art_png).decode("ascii")
    art_markup = ('<defs><clipPath id="card"><rect x="32" y="32" width="936" height="536" rx="30"/></clipPath></defs>'
                  f'<image x="386" y="32" width="600" height="480" clip-path="url(#card)" href="data:image/png;base64,{art_data}"/>')
    preview = ('<rect width="1000" height="600" fill="#0B1420"/>'
               '<rect x="32" y="32" width="936" height="536" rx="30" fill="#142532"/>'
               '<g transform="translate(72 80) scale(1.2)">' + "".join(s.svg() for s in logo()) + '</g>'
               '<text x="73" y="228" fill="#EAF7F7" font-family="Segoe UI,sans-serif" font-size="54" font-weight="700">miku music</text>'
               '<text x="75" y="267" fill="#9BB8C0" font-family="Segoe UI,sans-serif" font-size="19">Nhạc của bạn. Thế giới của bạn.</text>'
               '<path d="M76 303H205" stroke="#52E0CE" stroke-width="5" stroke-linecap="round"/>'
               '<path d="M220 303H250" stroke="#F26BAA" stroke-width="5" stroke-linecap="round"/>'
               + art_markup)
    put(BRAND / "brand-preview.svg", svg([], 1000, 600, preview))
    put(BRAND / "brand-preview.png", rasterize(BRAND / "brand-preview.svg", [1000])[1000])
    packaged_shared = sum(p.stat().st_size for p in BRAND.rglob("*")
                          if p.is_file() and "source" not in p.parts and not p.name.startswith("brand-preview"))
    print(f"Generated {len(ICON_PATHS)} shared icons, brand family, artwork, launcher assets; shared payload {packaged_shared:,} bytes")


if __name__ == "__main__":
    main()
