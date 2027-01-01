# Tạo GitHub release

Cần Node.js 22+, Git và quyền ghi nội dung repository GitHub. Script không yêu cầu cài thêm dependency hoặc GitHub CLI.

Release dành cho người dùng tải và cài app, chỉ đính kèm hai gói: `Miku-Music.apk` cho điện thoại Android và `Miku-Music-Windows-x64.zip` cho Windows PC. Mã web giữ trong repository để preview, không phát hành ZIP web. Tài liệu cấu hình Google giữ trong thư mục `docs`, checksum dùng để kiểm tra nội bộ, không đính kèm các tệp này vào release.

1. Chạy kiểm thử, build APK bằng `scripts/build-android.ps1` và ZIP Windows portable bằng `scripts/build-windows.ps1`.
2. Viết release notes về tính năng, cách cài APK Android và giải nén/chạy app Windows dành cho người dùng. Có thể tạo `SHA256SUMS.txt` cho APK/ZIP để kiểm tra nội bộ. Không đưa khóa ký Android, mật khẩu hay file `.env` vào bản phát hành. Giữ khóa ký hiện tại để APK cập nhật được bản đã cài.
3. Commit và push mã nguồn. Lấy SHA đầy đủ bằng `git rev-parse HEAD`. Release chỉ trỏ tới commit đã có trên GitHub.
4. Kiểm tra kế hoạch bằng `--dry-run`, rồi chạy cùng lệnh sau khi bỏ cờ đó:

```powershell
node scripts/publish-release.mjs --tag v0.2.0 --target <SHA-40-ký-tự> --notes dist/release-notes.md --asset dist/android/Miku-Music.apk --asset dist/Miku-Music-Windows-x64.zip --dry-run
```

Repository mặc định lấy từ `origin` thuộc `github.com`; có thể truyền `--repo MinQuan-kun/MyMusicApp`. Dùng `--title` để đổi tên release, `--prerelease` cho bản thử nghiệm. Script không tự commit hoặc push và không thay thế release/tag đã tồn tại.

Xác thực dùng `GH_TOKEN`, tiếp đến `GITHUB_TOKEN`, hoặc Git credential helper đang đăng nhập. Token cần quyền **Contents: write** với repository; credential chỉ dùng trong bộ nhớ và không được in ra hay ghi xuống file. Không truyền token vào tham số dòng lệnh.

Script tạo release ở trạng thái **draft**, tải và kiểm tra đủ assets rồi mới công bố. Nếu lỗi sau khi tạo draft, bản nháp được giữ lại để kiểm tra trên GitHub. Xử lý draft đó thủ công trước khi chạy lại; script không ghi đè hoặc tự xóa dữ liệu.

## Google sign-in trên Android

Đăng nhập Google trên Android cần cấu hình OAuth của chủ dự án. Client ID là cấu hình công khai; client secret không thuộc APK. Nếu chưa có cấu hình, release notes phải ghi rõ đăng nhập Google chưa được kích hoạt và chưa được kiểm chứng với tài khoản thật. Bản thử nghiệm nên dùng `--prerelease`; chế độ nghe nhạc cục bộ vẫn hoạt động độc lập.
