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
5. **Tách loa** tắt Auracast trên tất cả các loa.

### Chọn loa phát

![Hai loa đang tách, có đánh số](docs/vi-guide-apart.jpg)

1. **Kéo loa này chạm vào loa kia.** Loa bạn kéo sẽ là loa phát.
2. Hoặc bấm **Ghép loa**: loa chính chọn trong Cài đặt sẽ phát.

### EQ và tùy chọn của từng loa

Bấm vào một loa để mở bảng của loa đó.

![Bảng của một loa, có đánh số](docs/vi-guide-panel.jpg)

1. **Kiểu có sẵn:** bấm là áp dụng ngay.
2. **Tự chỉnh:** kéo sợi dây lên xuống ở từng dải, rồi bấm **Áp dụng cho loa**.
3. **Phát từ loa này:** chuyển loa này thành loa phát.
4. **Tắt Auracast:** chỉ đưa loa này ra khỏi nhóm.
5. **Ngắt âm thanh:** nhường loa cho điện thoại. App để yên cho tới khi bạn nối lại.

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
| Go 4 ngừng phát | Loa tự ngừng khoảng 10 giây sau khi máy tính im tiếng, có tiếng là phát lại |
| Ghép lâu sau khi app bị tắt ngang | Loa có thể từ chối điều khiển khoảng 20 giây. App vẫn tiếp tục thử |

Nhật ký ở góc trên ghi từng bước; file nằm ở `%APPDATA%\Aura Voice\aura-voice.log`.

Danh sách loa, cách build, giấy phép MIT và các nguồn tham khảo: xem [README tiếng Anh](README.md#speakers).
