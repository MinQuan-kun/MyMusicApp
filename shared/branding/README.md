# Miku Music — bộ nhận diện Midnight Sky Blue

Biểu tượng **đĩa vinyl + nốt nhạc + ngôi sao 4 cánh**, bộ 32 icon vector sắc nét và hình minh họa anime flat-cel pastel nguyên bản hòa nền **Midnight Sky Blue (`#07111F`)** dùng đồng bộ cho **Windows**, **Android** và **Web preview**. Mọi tài nguyên được đóng gói cục bộ để hiển thị offline.

## Màu và cách sử dụng

| Vai trò | Màu |
| --- | --- |
| Nền chính | `#07111F` |
| Bề mặt | `#0E1C30` |
| Bề mặt nổi | `#162A45` |
| Viền tinh tế | `#213B5E` |
| Màu chính (Sky Blue) | `#56CCF2` |
| Điểm nhấn (Ice Cyan) | `#7CE8E0` |
| Chữ chính / nét icon | `#EDF6FF` |
| Chữ phụ | `#8EA9C9` |

- `logo.svg`: biểu tượng đĩa vinyl + nốt nhạc đôi + ngôi sao băng trên nền trong suốt; dùng từ 24 px trở lên.
- `logo-white.svg`: bản đơn sắc trắng cho thông báo và icon hệ thống.
- `wordmark.svg`: logo và tên “miku MUSIC”.
- `miku-art.png` / Android `res/drawable-nodpi/miku_art.webp`: chân dung anime flat-cel pastel 640 × 480 hòa mượt vào nền xanh đêm `#07111F`.
- Android `res/drawable-nodpi/miku_cover.webp` & Web `apps/web/public/art/miku.webp`: ảnh bìa vuông cắt sát nhân vật.
- `apps/web/public/art/hero.webp`: banner 1280 × 720 Midnight Sky Blue.
- `icons/*.svg`: 32 icon 24 × 24 sắc nét dùng chung cả 3 bản.
- `app-icon.svg`, `app.ico`: icon ứng dụng Windows (16, 24, 32, 48, 64, 128, 256 px) và Web favicon/PWA (`app-192.png`, `app-512.png`).
- `tray.rgba` / `tray.png`: icon khay hệ thống Windows 32 × 32 RGBA.
- `brand-preview.svg` và `brand-preview.png`: bảng xem trước, **không đóng gói vào ứng dụng**.

## Tạo lại tài nguyên

```powershell
py -3.11 -m pip install Pillow
npm install --prefix .tools/branding --no-fund --no-audit @resvg/resvg-js
py -3.11 scripts/generate-branding.py
```

Ảnh nguồn gốc đặt tại `shared/branding/source/` (`miku-hero.jpg` cùng 6 bìa mix nền đêm: `city.jpg`, `bloom.jpg`, `mountains.jpg`, `ocean.jpg`, `sunset.jpg`, `sky.jpg`). Tất cả là tranh minh họa nguyên bản tạo riêng cho dự án Miku Music.
