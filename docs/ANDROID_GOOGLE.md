# Bật đăng nhập Google trên Android

Miku Music 0.2.0 dùng Android Credential Manager và thư viện GoogleID chính thức. Đăng nhập là tùy chọn: không cần tài khoản để nhập nhạc, phát nền hoặc nghe offline. Hồ sơ chỉ giữ trong phiên đang chạy; không lưu ID token, không đồng bộ hoặc tải thư viện lên Google.

Web Client ID công khai của dự án đã được đặt mặc định trong bản build: `662819733179-na9h80pellpnf5q43fc0ot9ugdgp381e.apps.googleusercontent.com`. Android client đã đăng ký trong cùng dự án: `662819733179-s1nr30d6engq7ub147n8itaahh13vi66.apps.googleusercontent.com`. Chủ dự án cần bảo đảm Android client dùng đúng package/SHA-1 bên dưới và tài khoản thử nghiệm được phép đăng nhập. Chưa kiểm chứng đăng nhập thật trên thiết bị có Google Play services.

## Tạo cấu hình Google

1. Mở [Google Cloud Console](https://console.cloud.google.com/), tạo hoặc chọn dự án của bạn. Trong **Google Auth Platform**, thiết lập tên ứng dụng, email hỗ trợ và đối tượng sử dụng. Nếu ứng dụng còn ở chế độ Testing, thêm địa chỉ Google của bạn vào danh sách test users.
2. Tạo OAuth client loại **Web application**. Sao chép **Client ID** công khai kết thúc bằng `.apps.googleusercontent.com`. Android Credential Manager cần ID loại Web này; ứng dụng không dùng client secret.
3. Tạo thêm OAuth client loại **Android** trong cùng dự án, dùng package `com.minh.mikumusic` và **SHA-1 của khóa ký APK bạn cài**. APK debug và APK release có thể dùng khóa khác nhau, do đó cần các Android client tương ứng khi kiểm tra cả hai bản.
4. SHA-1 của APK có thể xem mà không tiết lộ khóa ký:

   ```powershell
   .\.tools\android-sdk\build-tools\36.0.0\apksigner.bat verify --print-certs .\dist\android\Miku-Music.apk
   ```

   Dùng dòng `Signer #1 certificate SHA-1 digest`. Không tạo khóa ký mới chỉ để cấu hình Google; dùng đúng khóa release hiện tại để APK vẫn cập nhật được bản đã cài.

   Khóa release cá nhân hiện tại của dự án có SHA-1 **`32:D7:D8:3F:F9:A8:15:27:28:F9:21:CA:AC:C2:34:04:E0:FE:F5:F5`**, package **`com.minh.mikumusic`**. Kiểm tra lại APK bạn tải trước khi cấu hình. Bản debug của CI dùng khóa khác, cần một Android OAuth client với SHA-1 tương ứng; không dùng SHA-1 debug cho bản release này.
5. Trên Android, mở **Tài khoản** ở góc trên hoặc **Cài đặt → Thiết lập Google (chủ ứng dụng)**. Dán Web Client ID công khai từ bước 2 và lưu, sau đó nhấn **Đăng nhập bằng Google**. Cấu hình công khai này được giữ trên thiết bị; không cần build lại APK. Để trống trường để quay về cấu hình mặc định của bản cài.

Việc quản lý Google OAuth project/client thực hiện bằng tài khoản Google của chủ dự án. Khi chưa có cấu hình hợp lệ, ứng dụng hiển thị hướng dẫn và vẫn hoạt động ở chế độ khách/offline; không giả đăng nhập thành công.

## Điền Android OAuth client cho APK release hiện tại

1. Mở [Google Auth Platform → Clients](https://console.cloud.google.com/auth/clients). Ở thanh trên cùng, chọn đúng dự án đang chứa **Web application client** của Miku Music.
2. Chọn **Create client**. Nếu dùng giao diện cũ: **APIs & Services → Credentials → Create credentials → OAuth client ID**.
3. Chọn **Application type: Android**, rồi điền:

   | Trường | Giá trị |
   | --- | --- |
   | Name | `Miku Music Android Release` |
   | Package name | `com.minh.mikumusic` |
   | SHA-1 certificate fingerprint | `32:D7:D8:3F:F9:A8:15:27:28:F9:21:CA:AC:C2:34:04:E0:FE:F5:F5` |

4. Chọn **Create**. Nếu có mục xác minh quyền sở hữu ứng dụng qua Google Play Console, có thể bỏ qua khi đang cài APK trực tiếp để thử. Bản phân phối qua Google Play cần cấu hình theo chữ ký app signing của Google Play.
5. Trở lại **Clients** và kiểm tra cùng dự án có đủ hai loại: **Web application** và **Android**. Nếu dự án ở chế độ **Testing**, vào **Audience → Test users → Add users**, thêm email sẽ dùng đăng nhập.
6. Mở Miku Music → **Cài đặt → Thiết lập Google (chủ ứng dụng)**. Dán **Client ID của Web application** và lưu, rồi đăng nhập. Android client đăng ký package/chữ ký với Google; không dán Android Client ID vào ô Web Client ID trong app.

Chỉ cần tạo client release trên nếu bạn cài `Miku-Music.apk` do dự án ký bằng khóa hiện tại. Khi thử APK debug, đọc SHA-1 từ chính APK debug bằng `apksigner` và tạo một Android client khác trong cùng dự án. Không dùng một SHA-1 chung cho hai APK có khóa khác nhau. Không cần tạo khóa ký mới hoặc tải khóa ký lên Google.

## Cấu hình khi build

Có thể thay Client ID mặc định của dự án bằng biến môi trường hoặc Gradle property có cùng tên. Giá trị không rỗng sẽ thay cấu hình mặc định:

```powershell
$env:MIKU_GOOGLE_WEB_CLIENT_ID = '123456789-example.apps.googleusercontent.com'
.\scripts\build-android.ps1
```

Hoặc chạy Gradle với `-PMIKU_GOOGLE_WEB_CLIENT_ID=123456789-example.apps.googleusercontent.com`. Chỉ Client ID công khai được đưa vào `BuildConfig.GOOGLE_WEB_CLIENT_ID`; không đưa client secret, khóa ký hoặc mật khẩu vào Git.

## Kiểm tra và giới hạn

- Kiểm tra trên thiết bị có Google Play services, tài khoản Google và mạng hoạt động. Emulator AOSP/ATD không có Google Play services sẽ không đăng nhập được; ứng dụng xử lý tình huống này và giữ chế độ offline.
- Thử hủy bộ chọn tài khoản, đăng nhập, đăng xuất, đổi cấu hình và mở lại app. Đăng xuất gọi `clearCredentialState`; nhạc và playlist được giữ nguyên. Hồ sơ trong bộ nhớ sẽ hết khi tiến trình app bị đóng.
- Nếu báo lỗi cấu hình, kiểm tra loại Web Client ID, dự án Google, package, SHA-1 của đúng APK và danh sách test users. SHA-1 thay đổi khi khóa ký thay đổi.
- Hiện tài khoản chỉ phục vụ hiển thị hồ sơ trên thiết bị. Khi bổ sung backend/đồng bộ sau này, backend phải kiểm tra ID token bằng thư viện chuẩn, gồm chữ ký, issuer, audience, thời hạn và nonce; hồ sơ hiển thị không được dùng để cấp quyền truy cập dữ liệu máy chủ.

Tài liệu chính thức: [Sign in with Google qua Credential Manager](https://developer.android.com/identity/sign-in/credential-manager-siwg), [thiết lập Google Auth Platform](https://developers.google.com/identity/gsi/web/guides/get-google-api-clientid).
