# Miku Music — bộ nhận diện

Logo tai nghe tối giản và bộ icon được vẽ riêng cho dự án. Ảnh anime do người dùng cung cấp được cắt và tối ưu cho cả Windows và Android. Tài nguyên được đóng gói trong ứng dụng để hiển thị offline.

## Màu và cách sử dụng

| Vai trò | Màu |
| --- | --- |
| Nền chính | `#0B1420` |
| Bề mặt | `#142532` |
| Màu nhận diện / thao tác chính | `#52E0CE` |
| Điểm nhấn | `#F26BAA` |
| Chữ chính / nét icon | `#EAF7F7` |

- `logo.svg`: logo tai nghe trên nền trong suốt; dùng từ 24 px trở lên.
- `logo-white.svg`: bản trắng đơn sắc để dùng trên nền tối hoặc có màu.
- `wordmark.svg`: logo và tên “miku MUSIC”; giao diện ứng dụng có thể ghép logo với chữ native để giữ chữ sắc nét theo DPI.
- `miku-art.png` chứa ảnh chân dung 540 × 432 với cạnh trái và đáy mờ dần để ghép vào banner tối. Giữ nguyên tỉ lệ và đặt bên phải nội dung.
- `source/miku-portrait.png` lưu bản cắt gốc từ ảnh người dùng cung cấp. Vùng cắt của ảnh 1000 × 1000 là `(100, 0, 938, 670)`, loại phần chữ và logo ở dưới. Tệp nguồn chỉ dùng để tạo lại tài nguyên.
- `icons/*.svg` gồm 32 icon trong hệ tọa độ 24 × 24. Các nút phát, dừng và chuyển bài dùng hình đặc để rõ ở kích thước nhỏ. Icon có thể đổi màu bằng tint. Mỗi nút vẫn cần tên trợ năng native.
- `app-icon.svg`, `app.ico`: icon ứng dụng Windows. ICO có các kích thước 16, 24, 32, 48, 64, 128 và 256 px.
- `tray.rgba`: 32 × 32 × 4 byte RGBA, không có header; `tray.png` là bản PNG trong suốt tương ứng.
- `brand-preview.svg` và `brand-preview.png`: bảng xem trước, **không đóng gói vào ứng dụng**.

Android dùng VectorDrawable cho logo và icon trong `res/drawable`, ảnh chân dung WebP trong `res/drawable-nodpi/miku_art.webp`, adaptive launcher icon trên API 26+, monochrome launcher icon trên API 33+ và PNG launcher dự phòng cho Android 7. Icon thông báo `ic_music_notification` là hình trắng đơn sắc, không dùng hình nền icon ứng dụng.

## Tạo lại tài nguyên

Nguồn hình học và bảng màu nằm trong `scripts/generate-branding.py`. Chạy tại thư mục gốc dự án trên Windows:

```powershell
py -3.11 -m pip install Pillow
npm install --prefix .tools/branding --no-fund --no-audit @resvg/resvg-js
py -3.11 scripts/generate-branding.py
```

Pillow và resvg chỉ phục vụ sinh ICO/PNG khi phát triển; không được nhúng vào EXE/APK. SVG và VectorDrawable của logo và icon được sinh từ cùng một tập đường vector. PNG và WebP chân dung được tạo từ cùng bản cắt nguồn, giữ nguyên nét mặt và chỉ thay đổi độ trong suốt ở các cạnh. Không cần khóa API hoặc dịch vụ tạo ảnh.

## Nguồn và ghi nhận

Logo tai nghe và icon chức năng là các nét vector được dựng riêng trong mã nguồn dự án. Ảnh chân dung Hatsune Miku do người dùng cung cấp, nguồn xuất bản ban đầu chưa được xác minh. Nhân vật Hatsune Miku thuộc Crypton Future Media. Miku Music là tên ứng dụng cá nhân của dự án.
