# Kết quả kiểm chứng

## Native 0.2.1 — giao diện Windows và Android

- Giữ bố cục ba cột và thanh phát cố định trên Windows; Android dùng Home/Tìm kiếm/Thư viện, mini-player và trình phát đầy đủ. Bảng màu riêng gồm nền xanh đêm, xanh ngọc, xanh lam, hồng nhẹ, trắng và xám; ảnh bìa đóng gói cục bộ.
- Windows: 12 unit tests qua, 1 test metadata có mạng bỏ qua; Clippy `-D warnings` qua. Kiểm thử gồm lưu yêu thích qua lần mở lại, xử lý thiết lập hỏng, lịch sử tối đa 8 bài và chọn bài trong hàng đợi mà không đổi thứ tự.
- Android: 9 unit tests qua, 1 network test bỏ qua; lint debug 0 lỗi / 81 cảnh báo, lintVitalRelease và build release qua sau đổi theme. Bổ sung kiểm thử danh sách ID yêu thích/lịch sử bị hỏng hoặc trùng lặp. APK ký v2 hợp lệ, versionName `0.2.1`, versionCode `3`, 3.001.135 byte; giữ khóa ký hiện tại.
- Windows: `cargo check --locked` và build release qua sau đổi theme. ZIP portable 14.076.234 byte, kiểm tra toàn vẹn ZIP và SHA-256 của EXE bên trong trùng với EXE release vừa build. Không đóng gói thư viện kiểm thử hoặc nhạc mẫu.
- Đã quan sát được bố cục Windows mới trước lượt đổi palette cuối. Người dùng nhấn Escape dừng Computer Use trong lúc chuẩn bị preview cuối, nên dừng thao tác giao diện; chưa chụp và kiểm tra trực quan palette cuối. ATD Android cài APK thành công nhưng screencap treo sau khi bật drawing, chưa có ảnh Android mới đáng tin cậy. Không dùng ảnh cũ làm preview của bản này.
- Chưa kiểm chứng lại đăng nhập Google thật, nguồn YouTube, RAM/pin hoặc phát nền dài hạn trên điện thoại thật trong lượt đổi UI này. Các kết quả web và 0.2.0 bên dưới là lịch sử, không phải kiểm chứng của giao diện native mới.

## Gói phát hành Windows PC và Android

- Release dành cho người dùng chỉ đính kèm `Miku-Music-Windows-x64.zip` và `Miku-Music.apk`; web giữ trong repository để preview.
- Windows: chạy lại 9 test qua, 1 test metadata có mạng bỏ qua; release build thành công. ZIP portable 10.407.000 byte gồm EXE, hướng dẫn sử dụng, thông báo bên thứ ba và manifest bộ hỗ trợ.
- Giải nén chính ZIP phát hành và chạy `Miku-Music.exe --smoke-test` thành công, thoát mã 0 sau khi khởi tạo giao diện, thư viện tạm và audio engine. Lượt này chưa kiểm tra lại thao tác giao diện hoặc phát nhạc dài hạn.
- Source Windows không đổi so với commit của tag `v0.2.0-beta.1`; Cargo version của Windows vẫn là `0.1.0`. Google sign-in mới thuộc Android, chưa có trên Windows. Kết quả Android 0.2.0 được ghi bên dưới; APK đã phát hành được giữ nguyên.

## Mobile 0.2.0 — bản phát hành thử nghiệm

### Web

- `node --test src/auth.test.js`: 5 kiểm thử qua. Credential thử nghiệm được ký bằng khóa tạm; kiểm tra chữ ký, audience, issuer, nonce, hạn dùng, thời gian phát hành, callback lặp và đăng xuất khi đang xác minh. Không dùng tài khoản Google giả để báo đăng nhập thật.
- `npm run build` thành công. JavaScript 75,08 KB (25,40 KB gzip), CSS 45,17 KB (9,96 KB gzip), chưa tính ảnh/font.
- Chromium qua agent-browser: không tràn ngang ở 320/360/390/430 px, landscape 844×390 và desktop 1440×900. Navigation mobile, tìm kiếm giữ focus, thư viện, full player và tài khoản hoạt động; nút điều khiển chính đạt 44 px trở lên.
- Nhập hai WAV im lặng: phát thực, tua 45 giây, chuyển bài, thích và trạng thái mini/full player đồng bộ. Tải lại offline khôi phục file, bài cuối và yêu thích; nhạc cục bộ vẫn phát.
- Queue mobile có backdrop, inert, bẫy Tab và Escape; đóng queue mở từ full player trả focus về mini player. Nút mở queue từ full player cũng hoạt động khi panel desktop đã mở.
- Web Client ID công khai của chủ dự án đã có trong `config.json`. Nút Google Identity Services chính thức tải thành công tại `http://127.0.0.1:4173/`, không có lỗi JavaScript trong lượt kiểm tra cuối. Chưa thử hoàn tất đăng nhập với tài khoản Google thật, origin triển khai thật hoặc Safari/iOS.

### Android

- 7 unit tests qua, 1 network smoke test bỏ qua. Lint debug: 0 lỗi, 68 cảnh báo, gồm cảnh báo thư viện/lint/toolchain cũ; chưa coi đây là bản không có cảnh báo.
- Build release thành công sau khi thêm Web Client ID công khai làm mặc định. `apksigner verify --print-certs` thành công; package `com.minh.mikumusic`, versionCode `2`, versionName `0.2.0`.
- APK khoảng 2,75 MB, giữ khóa ký release hiện tại: SHA-1 `32:D7:D8:3F:F9:A8:15:27:28:F9:21:CA:AC:C2:34:04:E0:FE:F5:F5`.
- Cài cập nhật bằng `adb install -r` thành công trên AOSP ATD API 35, giữ nguyên 5 bài offline. UI hierarchy bản APK cuối xác nhận header tài khoản/thêm nhạc, tìm kiếm, bộ lọc, thư viện, mini player và navigation.
- Emulator host bị ngắt kết nối/thoát trong lượt kiểm tra UI, nên chưa hoàn tất kiểm tra trực quan, luồng tài khoản và phát nền của bản 0.2.0. Ảnh Android đen từ lượt lỗi không được dùng làm preview.
- ATD không có Google Play services. Chưa kiểm chứng đăng nhập/hủy/đăng xuất Google thật, RAM/pin hoặc phát nền dài hạn trên điện thoại thật. Android OAuth client/package/SHA-1 do chủ dự án quản lý trong Google Cloud; Client ID công khai không thay thế kiểm chứng trên thiết bị.

Web vẫn dừng khi đóng tab; APK dùng native Media3 để phát nền. Không có đồng bộ nhạc/playlist qua Google. Không kiểm chứng lại nguồn YouTube trong lượt mobile này.

## Web UI — kết quả trước mobile 0.2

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

Đây là kết quả lịch sử của lần đổi giao diện web trước mobile 0.2; kết quả build và giới hạn kiểm tra bản mới được ghi ở đầu tài liệu.
