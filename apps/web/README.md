# Miku Music Web

Giao diện web ba cột, nền tối và player cố định. Vite + JavaScript thuần, không có framework chạy kèm.

```powershell
cd apps/web
npm ci
npm run dev
```

Mở địa chỉ Vite in ra trong terminal. Build bằng `npm run build`, xem bản build bằng `npm run preview`. Khi triển khai, phục vụ nội dung `dist/` tại gốc một website HTTPS.

- Nhập MP3, WAV, FLAC, OGG, M4A… Khả năng giải mã tùy trình duyệt.
- File nhập được lưu bằng IndexedDB trên trình duyệt hiện tại. Thư viện không đồng bộ với bản native. Có thể xóa từng bài trong trang Offline; nên giữ bản gốc vì trình duyệt có thể thu hồi dữ liệu trang web.
- Bản production lưu giao diện, ảnh và font bằng service worker sau lượt truy cập đầu. File đã nhập có thể nghe khi offline sau khi giao diện đã lưu xong.
- Play/pause, seek, volume, shuffle, repeat, queue, thích bài hát, tìm kiếm và thu gọn hai panel có tương tác. Phím Space điều khiển phát; Ctrl/Cmd K mở tìm kiếm.
- Các bài/playlist mẫu chỉ minh họa UI, không chứa audio. Nhập file cá nhân để nghe thật. Web hiện chưa hỗ trợ phát link YouTube.
- Khi đóng tab, nhạc dừng. Phát khi chuyển ứng dụng hoặc khóa màn hình phụ thuộc trình duyệt và hệ điều hành; nhu cầu phát nền ổn định nên dùng bản native.

Ảnh anime do người dùng cung cấp. Nguồn ảnh phong cảnh xem `public/art/credits.json`. Inter được lưu cục bộ theo giấy phép OFL trong `public/fonts/OFL.txt`.
