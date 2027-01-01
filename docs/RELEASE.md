# Tạo GitHub release

Cần Node.js 22+, Git và quyền ghi nội dung repository GitHub. Script không yêu cầu cài thêm dependency hoặc GitHub CLI.

Release dành cho người dùng tải và cài app. Bản Android/web chỉ đính kèm `Miku-Music.apk` và `Miku-Music-Web.zip`; tài liệu cấu hình Google giữ trong thư mục `docs` của repository, checksum dùng để kiểm tra nội bộ, không đính kèm các tệp này vào release.

1. Chạy kiểm thử, build APK bằng `scripts/build-android.ps1` và build web bằng `npm ci`, `npm run build` trong `apps/web`.
2. Đóng gói nội dung `apps/web/dist` thành ZIP và viết release notes về tính năng, cách cài dành cho người dùng. Có thể tạo `SHA256SUMS.txt` cho APK/ZIP để kiểm tra nội bộ. Không đưa khóa ký Android, mật khẩu hay file `.env` vào bản phát hành. Giữ khóa ký hiện tại để APK cập nhật được bản đã cài.
3. Commit và push mã nguồn. Lấy SHA đầy đủ bằng `git rev-parse HEAD`. Release chỉ trỏ tới commit đã có trên GitHub.
4. Kiểm tra kế hoạch bằng `--dry-run`, rồi chạy cùng lệnh sau khi bỏ cờ đó:

```powershell
node scripts/publish-release.mjs --tag v0.2.0 --target <SHA-40-ký-tự> --notes dist/release-notes.md --asset dist/android/Miku-Music.apk --asset dist/Miku-Music-Web.zip --dry-run
```

Repository mặc định lấy từ `origin` thuộc `github.com`; có thể truyền `--repo MinQuan-kun/MyMusicApp`. Dùng `--title` để đổi tên release, `--prerelease` cho bản thử nghiệm. Script không tự commit hoặc push và không thay thế release/tag đã tồn tại.

Xác thực dùng `GH_TOKEN`, tiếp đến `GITHUB_TOKEN`, hoặc Git credential helper đang đăng nhập. Token cần quyền **Contents: write** với repository; credential chỉ dùng trong bộ nhớ và không được in ra hay ghi xuống file. Không truyền token vào tham số dòng lệnh.

Script tạo release ở trạng thái **draft**, tải và kiểm tra đủ assets rồi mới công bố. Nếu lỗi sau khi tạo draft, bản nháp được giữ lại để kiểm tra trên GitHub. Xử lý draft đó thủ công trước khi chạy lại; script không ghi đè hoặc tự xóa dữ liệu.

## Google sign-in trong bản phát hành

Đăng nhập Google thật cần cấu hình OAuth của chủ dự án. Client ID là cấu hình công khai; client secret không thuộc APK hay mã web. Nếu chưa có cấu hình, release notes phải ghi rõ đăng nhập Google chưa được kích hoạt và chưa được kiểm chứng với tài khoản thật. Bản thử nghiệm nên dùng `--prerelease`; chế độ nghe nhạc cục bộ vẫn hoạt động độc lập.

Web cần được phục vụ qua HTTPS (hoặc localhost khi phát triển), không mở trực tiếp `index.html` bằng `file://`. ZIP web là nội dung để triển khai, không phải bộ cài Android.
