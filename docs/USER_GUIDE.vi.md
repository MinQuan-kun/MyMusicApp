# Miku Music

## Cài đặt và nghe nhạc

- Android: cài `Miku-Music.apk`. App mới có mã `com.minh.mikumusic`, cài song song với bản Flutter cũ.
- Windows 10/11 x64: giải nén gói portable rồi mở `Miku-Music.exe`. Dữ liệu được lưu trong thư mục AppData của tài khoản Windows, độc lập với vị trí tệp EXE.
- Chọn **Tệp nhạc / Nhập tệp nhạc** để nhập MP3, M4A/AAC, FLAC, WAV hoặc Ogg/Vorbis. App giữ một bản sao trong thư viện riêng, nên dung lượng nhạc tăng theo tệp đã nhập.
- Tạo playlist, thêm bài qua menu bài hát trên Android hoặc chọn bài rồi **Vào playlist** trên Windows. Có thể đổi tên, xóa và thay đổi thứ tự bài trong playlist.
- Chạm **Phát** để phát danh sách đang xem. Các nút tua, trộn, lặp và hàng đợi điều khiển cùng một trình phát.

## Giao diện nghe nhạc

- Windows: dùng thanh bên để mở thư viện, tìm kiếm hoặc playlist. Có thể thu gọn thư viện và bật/tắt panel đang phát/hàng đợi để dành thêm chỗ cho danh sách bài hát.
- Android: chuyển giữa Trang chủ, Tìm kiếm và Thư viện bằng thanh điều hướng dưới. Chạm mini-player để mở trình phát đầy đủ; mở hàng đợi để chọn bài đang chờ.
- Nút trái tim lưu hoặc bỏ bài yêu thích trên thiết bị. Thẻ nghe gần đây lấy từ những bài đã phát; ứng dụng không kèm bài nhạc mẫu.
- Ảnh phong cảnh/anime là ảnh bìa mặc định của dự án, không phải ảnh album lấy từ nguồn trực tuyến. Thao tác phát, tua và chuyển bài luôn điều khiển trình phát thật.

## YouTube và offline

Dán link một video YouTube, hoặc dùng menu Chia sẻ của YouTube trên Android. Bản này chưa tìm kiếm hay nhập cả playlist YouTube và chưa hỗ trợ livestream, đăng nhập hoặc video bị hạn chế truy cập.

Windows sẽ hỏi cài bộ hỗ trợ YouTube từ nguồn chính thức trong lần đầu (~24,5 MiB). Các tệp được kiểm tra SHA-256; có thể gỡ riêng từ thanh bên mà không xóa nhạc offline. Bộ hỗ trợ chỉ chạy khi lấy nguồn hoặc bắt đầu tải. Android tích hợp thư viện xử lý nguồn ngay trong APK.

Chọn **Tải offline** để lưu bài vào thiết bị. App ưu tiên bản đã lưu khi phát. Có thể hủy tải và thử lại; lần thử mới có thể bắt đầu từ đầu. **Xóa bản offline** giữ lại bài trong playlist. Với tệp local, thao tác này làm bài tạm thời không có nguồn; dùng **Chọn lại tệp** để khôi phục.

Không cần mạng để mở thư viện, sửa playlist hoặc nghe các bài có trạng thái **Offline**. Nhạc chỉ được tải khi người dùng yêu cầu. Video có thể ngừng hoạt động khi nguồn YouTube thay đổi; cập nhật ứng dụng/bộ hỗ trợ khi có phiên bản mới.

## Phát nền

Android tiếp tục phát khi khóa màn hình hoặc rời giao diện. Khi đang phát, vuốt giao diện khỏi màn hình gần đây không chủ động dừng dịch vụ. Thông báo và màn hình khóa có nút điều khiển. Một số hãng điện thoại giới hạn ứng dụng nền; cấu hình pin của thiết bị có thể ảnh hưởng việc phát.

**Buộc dừng**, hệ điều hành kết thúc tiến trình hoặc khởi động lại máy sẽ dừng âm thanh. Khi mở lại, app khôi phục hàng đợi/vị trí và chờ bấm Phát.

Windows đóng cửa sổ sẽ thu xuống khay hệ thống. Dùng menu biểu tượng ở khay để mở lại, phát/tạm dừng, chuyển bài hoặc **Thoát**. Nhấn Thoát sẽ dừng nhạc và lưu trạng thái.

## Sao lưu và chuyển máy

**Xuất danh sách** tạo ZIP chứa thông tin bài, liên kết và playlist. **Xuất kèm nhạc** thêm các tệp đang có trên thiết bị. Chuyển ZIP sang máy còn lại và chọn **Nhập bản sao lưu**. Playlist cùng ID sẽ được cập nhật theo bản sao lưu. Bản không kèm nhạc cần chọn lại tệp local hoặc tải lại bài YouTube.

Hai thiết bị có thư viện riêng; không tự đồng bộ. Nhập/xuất cần đủ dung lượng tạm. Hãy giữ một bản sao lưu trước khi xóa nhiều bài.
