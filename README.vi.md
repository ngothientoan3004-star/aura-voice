# Aura Voice

![Go 4 cất tiếng, Go 5 vọng lại](docs/vi-linked.jpg)

**[English](README.md)**

App Windows điều khiển loa JBL di động qua Bluetooth: ghép loa bằng Auracast, âm lượng, EQ và pin, không cần điện thoại.

Làm cho cặp **JBL Go 4 + JBL Go 5**, và mới thử thật trên hai loa này. App không chính thức, không liên quan tới JBL hay Harman.

## Cài đặt

1. Ghép đôi cả hai loa với Windows: **Settings > Bluetooth & devices > Add device**.
2. Tải file zip ở trang [Releases](../../releases/latest) rồi giải nén.
3. Bấm chuột phải vào `install.ps1`, chọn **Run with PowerShell**.

App cài vào `%LOCALAPPDATA%\Aura Voice`, không cần quyền quản trị, có lối tắt ở Start và Desktop. App chưa có chữ ký số nên Windows
có thể cảnh báo ở lần mở đầu.

Để đổi sang tiếng Việt: mở **Settings**, chọn **Language > Tiếng Việt**, rồi bấm **Save**.

Để gỡ app: tắt **Mở cùng Windows** trong Cài đặt, thoát app ở khay hệ thống, rồi xóa lối tắt, thư mục `%LOCALAPPDATA%\Aura Voice` và
`%APPDATA%\Aura Voice` (cài đặt và nhật ký).

## Cách dùng

### Ghép hai loa

Bật cả hai loa. Khi Windows đã nối cả hai, app tự ghép, thường chỉ mất vài giây.

![Màn hình chính có đánh số](docs/vi-guide-linked.jpg)

1. **Màu đỏ** là loa đang phát tiếng của máy tính và truyền đi.
2. **Màu xanh** là loa nhận và phát lại qua Auracast. Vòng quanh mỗi loa là mức pin.
3. **Âm lượng và tắt tiếng.** Khi đang ghép, thanh này chỉnh cho cả nhóm; loa nhận còn chỉnh được bằng nút trên loa.
4. **Phím nhạc:** lùi bài, phát hoặc dừng, tới bài.
5. **Chế độ** đã lưu, và nút để lưu chế độ mới.
6. **Tách loa** tắt Auracast trên tất cả các loa.

### Chọn loa phát

![Hai loa đang tách, có đánh số](docs/vi-guide-apart.jpg)

1. **Kéo loa này chạm vào loa kia.** Loa bạn kéo sẽ là loa phát.
2. Hoặc bấm **Ghép loa**: loa chính chọn trong Cài đặt sẽ phát.

### Chế độ: bạn đang nghe gì?

Mỗi chế độ nhớ âm lượng, EQ và loa phát. Bấm một lần là các loa trở lại như lúc lưu.

![Cửa sổ chế độ, có đánh số](docs/vi-guide-modes.jpg)

1. Chỉnh loa cho vừa ý, bấm **+ Chế độ** ở thanh dưới, rồi gõ tên: Nhạc, Phim, Podcast...
2. **Lưu chế độ.** Lưu lại cùng tên là ghi đè.
3. **Xóa** chế độ không dùng nữa.

### EQ và tùy chọn của từng loa

Bấm vào một loa để mở bảng của loa đó.

![Bảng của một loa, có đánh số](docs/vi-guide-panel.jpg)

1. **Kiểu có sẵn:** bấm là áp dụng ngay.
2. **Tự chỉnh:** kéo sợi dây lên xuống ở từng dải, rồi bấm **Áp dụng cho loa**.
3. **Phát từ loa này:** chuyển loa này thành loa phát.
4. **Tắt Auracast:** chỉ đưa loa này ra khỏi nhóm.
5. **Ngắt âm thanh:** nhường loa cho điện thoại. App để yên cho tới khi bạn nối lại.
6. **Tìm loa này:** phát tiếng bíp trên loa. Khi đang ghép, các loa cùng kêu.

**Go 4 không nhận EQ khi đang ghép.** Hãy chọn kiểu EQ trong app, rồi bấm nút Auracast trên loa một lần: app sẽ đặt EQ và ghép lại hai loa.

### Cài đặt

![Cài đặt, có đánh số](docs/vi-guide-settings.jpg)

1. **Ngôn ngữ:** tiếng Anh hoặc tiếng Việt.
2. **Loa chính:** loa phát mỗi khi app tự ghép.
3. **Tự ghép và tự nối lại.**
4. **Thu xuống khay khi đóng cửa sổ:** đóng cửa sổ thì app vẫn ghép loa và theo dõi pin.
5. **Thông báo pin yếu:** bật hoặc tắt, mức báo ở ngay bên dưới.

## Khi gặp trục trặc

| Bạn thấy | Cách xử lý |
|---|---|
| App báo loa chưa nhận điều khiển | Bấm nút Auracast trên loa đó một lần, hoặc tắt loa rồi bật lại |
| Loa đang bật mà không hiện | Xem Windows đã nối loa chưa, rồi bấm nút làm mới ở góc trên |
| Có hai loa trùng tên | Windows và app tìm loa theo tên khi chỉnh âm lượng. Đổi tên một loa trong cài đặt Bluetooth của Windows |
| App báo Bluetooth đang tắt | Bật Bluetooth trong Windows, app tự nhận lại sau vài giây |
| `install.ps1` báo thiếu WebView2 | Cài WebView2 Runtime theo đường dẫn hiện ra, thường chỉ Windows 10 cũ mới thiếu |
| Loa nghỉ sau khi dừng nhạc lâu | App giữ nhóm loa hoạt động trong 10 phút sau tiếng cuối cùng. Sau đó Go 4 tạm nghỉ, có tiếng là phát lại |
| Một loa trong nhóm bị mất tiếng | App tự nhận ra sau khoảng 15 giây và khởi động lại loa bị kẹt. Nhạc có thể ngắt vài giây |
| Ghép lâu sau khi app bị tắt ngang | Loa có thể từ chối điều khiển khoảng 20 giây. App vẫn tiếp tục thử |

Nhật ký ở góc trên ghi từng bước; file nằm ở `%APPDATA%\Aura Voice\aura-voice.log`.

## Loa của bạn có dùng được không?

App chỉ điều khiển loa JBL di động. Loa và tai nghe hãng khác chỉ hiện mức pin.

| Loa | Dùng được gì |
|---|---|
| Go 4, Go 5 | Mọi tính năng, đã thử thật |
| Loa có Auracast khác (Flip 7, Charge 6, Clip 5, Xtreme 4, Grip...) | Tự ghép, âm lượng, pin, chế độ. Mới thử giả định |
| Loa PartyBoost (Flip 5, Flip 6, Charge 5, Pulse 5...) | Bật tắt PartyBoost từng loa, âm lượng, pin, chế độ. Mới thử giả định |
| Đời cũ hơn (Flip 4, Charge 4...) | Âm lượng, pin, chế độ. Mới thử giả định |

"Thử giả định" là chạy app với tín hiệu loa tự tạo, không phải loa thật. Nếu loa của bạn chạy tốt hoặc bị lỗi, hãy báo ở mục
[Issues](../../issues) hoặc qua Gmail [ngothientoan3004@gmail.com](mailto:ngothientoan3004@gmail.com), kèm tên loa và nội dung Nhật ký.

## Góp ý và ủng hộ

Mọi góp ý, lỗi vui lòng báo qua Gmail: [ngothientoan3004@gmail.com](mailto:ngothientoan3004@gmail.com), kèm tên loa và nội dung **Nhật ký**.

Aura Voice miễn phí. Nếu thấy app hữu ích, bạn có thể ủng hộ tác giả bằng cách quét mã VietQR này trong app ngân hàng:

<img src="docs/support-qr.png" alt="Mã VietQR, Techcombank" width="280">

Danh sách loa, cách build, giấy phép MIT và các nguồn tham khảo: xem [README tiếng Anh](README.md#speakers).
