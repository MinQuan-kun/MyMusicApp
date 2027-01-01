# Kết quả kiểm chứng

## Web UI mới

Kiểm tra trên bản production Vite bằng Chromium qua agent-browser:

- Build thành công; JavaScript/CSS khoảng 20 KB gzip. Toàn bộ bản web gồm ảnh và font khoảng 0,5 MB trước nén, chưa tính nhạc người dùng nhập.
- Desktop 1440×1000 và mobile 390×844: ảnh tải đủ, không tràn ngang, panel và player có thể điều khiển. Font Inter được lưu cục bộ, có dấu tiếng Việt.
- Tìm bài, lọc mix, mở playlist, thích/bỏ thích, thu gọn thư viện và panel phải hoạt động. Bài mẫu không giả trạng thái đang phát.
- Nhập hai WAV im lặng 120 giây: thời gian phát thực tăng, pause dừng, seek, next/previous, volume và mute/unmute hoạt động. Kiểm tra cả volume bằng 0 rồi bật âm.
- Shuffle và ba trạng thái repeat cập nhật đúng. Logic hàng đợi đã kiểm tra trường hợp phát hết khi shuffle bật/repeat tắt, quay lại bài trước, khôi phục thứ tự gốc và thay/xóa hàng đợi.
- Tải lại trang: khôi phục hai file từ IndexedDB và trạng thái yêu thích.
- Tắt mạng rồi tải lại bản production: giao diện và ảnh tải được từ service worker, file cục bộ vẫn phát thực. Không có lỗi JavaScript trong các lượt kiểm tra này.

Chưa kiểm chứng Safari/iOS, Firefox hoặc hành vi khóa màn hình trên thiết bị thật. Web chưa phát link YouTube; khi đóng tab thì nhạc dừng. Các chức năng native bên dưới hoạt động độc lập.

## Native — kết quả từ các lượt triển khai trước

- Windows: 9 test qua, 1 test metadata có mạng bỏ qua; format và Clippy với `-D warnings` qua. Đã tạo bản EXE/ZIP release.
- Android: 5 test qua, 1 test mạng bỏ qua; lint và build APK qua. Đã thử giao diện 360dp, font scale 1.3, tìm kiếm, màn hình player, phát WAV offline, tự chuyển bài và phát nền trong lượt kiểm tra ngắn.
- Chưa hoàn tất kiểm tra trực quan cuối bản Windows; file picker Android chưa thử trên ATD do thiếu DocumentsUI. Chưa đo RAM, pin và phát nền lâu dài trên điện thoại thật.

Không chạy lại build native trong lần đổi giao diện web này.
