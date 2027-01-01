# Đăng nhập Google trên web

Bản web dùng Google Identity Services chính thức, chỉ tải thư viện Google khi mở nút đăng nhập. Thư viện nhạc vẫn được lưu trên thiết bị; đăng nhập chưa đồng bộ nhạc hoặc tạo tài khoản trên máy chủ.

`public/config.json` đã có Web Client ID công khai của dự án: `662819733179-na9h80pellpnf5q43fc0ot9ugdgp381e.apps.googleusercontent.com`. Chủ dự án vẫn cần thêm origin triển khai và tài khoản thử nghiệm trong Google Cloud. Không có client secret trong bản web hoặc APK.

## Cấu hình

1. Mở [Google Cloud Console](https://console.cloud.google.com/), chọn/tạo dự án. Trong **Google Auth Platform → Branding**, đặt tên Miku Music, email hỗ trợ và email liên hệ của bạn. Trong **Audience**, chọn External nếu dùng tài khoản Google cá nhân; khi còn ở chế độ Testing, thêm email của bạn vào Test users. Chỉ cần thông tin hồ sơ cơ bản `openid`, `email`, `profile`; không xin quyền Google Drive hoặc YouTube cho đăng nhập này.
2. Tạo OAuth client kiểu **Web application**.
3. Thêm đúng **Authorized JavaScript origins**, gồm origin triển khai HTTPS. Khi xem cục bộ, thêm `http://localhost`, `http://localhost:4173`, `http://localhost:5173`. Nếu mở bằng địa chỉ loopback IP, thêm riêng `http://127.0.0.1:4173` và `http://127.0.0.1:5173`; origin phải khớp chính xác giao thức, host và cổng đang mở. Ưu tiên dùng `localhost` khi thử đăng nhập.
4. Đặt client ID công khai vào `googleClientId` trong file runtime `config.json` ở gốc bản web, hoặc vào biến `VITE_GOOGLE_CLIENT_ID` trước khi build. Ví dụ `123456789-example.apps.googleusercontent.com`. Không đặt client secret trong frontend.
5. Nếu màn hình chấp thuận còn ở chế độ Testing, thêm các tài khoản thử nghiệm được phép đăng nhập.

Không cần client secret hoặc OAuth redirect URI cho nút popup Google Identity Services này. Thứ tự ưu tiên là cấu hình lưu trong trình duyệt, biến `VITE_GOOGLE_CLIENT_ID` không rỗng lúc build, rồi `config.json`. Khi dùng biến Vite, đổi client ID cần build lại web. Khi dùng file runtime, cập nhật `config.json` trên máy chủ rồi tải lại trang; file này được tải mới, không lưu trong service worker. Đồng thời bảo đảm origin mới đã được cho phép tại Google.

Để thử nhanh mà không build lại, mở **Tài khoản → Thiết lập Google cho chủ ứng dụng**, dán Client ID công khai và chọn **Lưu cấu hình**. Cấu hình này chỉ áp dụng trên trình duyệt hiện tại; các máy khác cần cấu hình riêng hoặc dùng `config.json` chung của bản triển khai. Không nhập client secret, mật khẩu hoặc khóa API vào ô này.

Tham khảo [thiết lập Google Identity Services](https://developers.google.com/identity/gsi/web/guides/get-google-api-clientid) và [quy tắc URI, bao gồm ngoại lệ localhost](https://developers.google.com/identity/protocols/oauth2/web-server#uri-validation).

## Phạm vi và hành vi

- Credential được xác minh bằng `jose` với khóa công khai Google, thuật toán RS256, issuer, audience, thời hạn và nonce dùng một lần. Mỗi lần thử lại có nonce mới.
- Credential và token không được lưu vào localStorage/IndexedDB. Hồ sơ được giữ trong bộ nhớ cho phiên hiện tại; tải lại trang cần đăng nhập lại. Hết hạn tự trở về trạng thái đăng xuất.
- Đăng xuất Miku Music không đăng xuất tài khoản Google khỏi trình duyệt và không xóa file nhạc.
- Cần mạng để đăng nhập/xác minh Google. Nhạc đã nhập vẫn nghe offline khi dùng chế độ khách.
- Đóng/hủy popup Google không đăng nhập và có thể bấm nút lại. Trình chặn popup/nội dung có thể khiến thư viện hoặc popup Google không mở được.
- Đây là hồ sơ cục bộ, không phải phiên xác thực cho API. Nếu thêm đồng bộ máy chủ sau này, máy chủ phải xác minh credential và phát phiên riêng trước khi cho phép truy cập dữ liệu.

Chưa có client ID thì UI phải hiển thị chưa cấu hình; không được giả trạng thái đăng nhập thành công.
