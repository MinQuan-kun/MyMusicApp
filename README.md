# Miku Music

Ứng dụng nghe nhạc cá nhân cho **Windows PC** và **điện thoại Android**, ưu tiên thư viện trên thiết bị, phát nền và nghe offline. Hai bản native hoạt động độc lập, không cần Node.js/MongoDB. Release dành cho người dùng gồm APK Android và ZIP Windows portable. Xem [tạo release](docs/RELEASE.md).

**Giao diện native 0.2.1:** nền xanh đêm nhiều lớp, nút phát xanh ngọc, chuyển sắc xanh lam và điểm hồng nhẹ; chữ trắng/xám giữ độ tương phản. Windows có thư viện thu gọn, bố cục ba cột và hàng đợi riêng; Android có Home/Search/Library, mini-player và trình phát đầy đủ. Ảnh bìa được đóng gói cục bộ; mục yêu thích và nghe gần đây dùng thư viện thật của bạn.

**Android 0.2:** có màn hình tài khoản Google tùy chọn. Đã đặt Client ID công khai của dự án; chủ ứng dụng cần kiểm tra package/chữ ký và tài khoản thử nghiệm theo [cấu hình Android](docs/ANDROID_GOOGLE.md). Đăng nhập thật cần kiểm chứng trên thiết bị của bạn. File nhạc vẫn lưu cục bộ, chưa có đồng bộ cloud.

**Web preview:** giữ mã nguồn trong `apps/web` để xem thử giao diện nền tối ba cột, bộ ảnh anime đồng bộ, thư viện, hàng đợi và thanh phát cố định; không đóng gói web vào release. Chạy `cd apps/web`, `npm ci`, `npm run dev`. Xem [hướng dẫn bản web](apps/web/README.md). Mã Flutter và server cũ đã được dọn khỏi thư mục gốc (vẫn có thể tra cứu qua lịch sử Git).

| Android | Windows |
| --- | --- |
| Kotlin, Android Views, Room, Media3 | Rust, Slint GPU (DX12/Vulkan + fallback software), SQLite, Rodio/Symphonia |
| Android 7+ (API 24) | Windows 10/11 x64 |
| NewPipeExtractor tích hợp | yt-dlp + QuickJS-NG cài lần đầu, kiểm tra SHA-256 |

Có nhập tệp nhạc, link một video YouTube, playlist có thứ tự, hàng đợi, trộn/lặp, lưu trạng thái, cache + prefetch bài YouTube kế tiếp, phím tắt trên Windows (`Space`, `Ctrl+F`, `←/→`, `Ctrl+←/→`), tải offline và sao lưu ZIP dùng chung. Thư viện hai máy riêng biệt; chuyển qua xuất/nhập. Nguồn YouTube không chính thức cần bảo trì khi phía nguồn thay đổi.

## Build trên Windows

Cần JDK 21, Rust 1.95+ MSVC, Visual Studio C++ Build Tools và Windows SDK x64.

```powershell
# Chuẩn bị Android SDK trong .tools nếu máy chưa có SDK
.\scripts\setup-android.ps1

# Chỉ cần nếu thiếu Windows SDK x64; dùng gói chính thức Microsoft NuGet
.\scripts\setup-windows-sdk.ps1

# Kiểm thử, lint, build và tạo APK đã ký để cài thử cá nhân
.\scripts\build-android.ps1

# Kiểm thử, build release và đóng gói portable
.\scripts\build-windows.ps1
```

Kết quả: `dist/android/Miku-Music.apk`, `dist/windows/Miku-Music.exe`, `dist/Miku-Music-Windows-x64.zip`.

Windows mặc định dùng AppData. Khi kiểm thử hoặc cần thư viện portable riêng, đặt biến môi trường `MIKU_DATA_DIR` thành đường dẫn tuyệt đối trước khi mở app.

Script Android tự tạo khóa ký cá nhân trong `.tools/signing` nếu không cung cấp `MIKU_KEYSTORE`, `MIKU_STORE_PASSWORD`, `MIKU_KEY_ALIAS`, `MIKU_KEY_PASSWORD`. Mật khẩu khóa cục bộ được bảo vệ bằng Windows DPAPI, không đưa lên Git. **Giữ khóa và thông tin khôi phục trước khi chuyển/cài lại Windows để có thể cập nhật APK đã cài.** CI tạo APK debug và release chưa ký, không sử dụng khóa cá nhân.

## Kiểm tra

```powershell
.\scripts\cargo-windows.ps1 test --locked
.\scripts\cargo-windows.ps1 -CargoArgs @('clippy', '--locked', '--', '-D', 'warnings')
cargo fmt --manifest-path apps/windows/Cargo.toml --check
cd apps/android
.\gradlew.bat :app:testDebugUnitTest :app:lintDebug
cd ..\web
node --test src/auth.test.js
npm run build
```

Xem [hướng dẫn sử dụng](docs/USER_GUIDE.vi.md), [định dạng sao lưu](docs/BACKUP_FORMAT.md), [phụ thuộc và giấy phép](docs/THIRD_PARTY.md), và [kết quả kiểm chứng](docs/VALIDATION.md). Chỉ số RAM/độ mượt trên điện thoại cần đo trên thiết bị thật; build thành công không thay thế kiểm thử phát nền thực tế.
