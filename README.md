<p align="center">
  <img src="assets/icon.png" width="112" alt="Biểu tượng puwdesk">
</p>

<h1 align="center">puwdesk</h1>

<p align="center">
  Hình nền động cho Windows, viết bằng Rust với Direct3D 11 và DirectComposition.<br>
  Phiên bản phát hành đầu tiên: <b>v1.0.1</b>.
</p>

<p align="center"><b>Tiếng Việt</b> · <a href="readme.en.md">English</a></p>

## Cài đặt

Tải trình cài đặt `puwdesk-setup-v<phiên bản>-x64.exe` ở [Releases](../../releases/latest). Chọn được thư mục, tạo lối tắt Start Menu và Desktop, bật chạy cùng Windows nếu muốn, và thêm mục gỡ cài đặt trong Settings → Apps. Cài vào Program Files sẽ hỏi quyền UAC, cài vào thư mục khác thì không. Khi gỡ, cài đặt người dùng ở `%LOCALAPPDATA%\PuwDesk` được giữ lại.

Cần Windows 10/11 x64 và card đồ họa hỗ trợ Direct3D 11. Không phải cài thêm Visual C++ Redistributable.

File chưa có chữ ký số nên Windows SmartScreen có thể cảnh báo khi mở. Chỉ tải từ trang Releases của repo này.

## Sử dụng

Nhấp phải icon ở khay hệ thống để mở cài đặt hoặc thoát. Giao diện có tiếng Việt và tiếng Anh. Chạy cùng Windows là tùy chọn, mặc định tắt.

Cửa sổ cài đặt có nền tối và chia làm bốn phần: Video, Ảnh, Theme và Chung. Phần Chung chứa ngôn ngữ, chạy cùng Windows và nút thoát.

Ở phần Video, bấm "Thêm video..." để đưa file `.mp4` hoặc `.mkv` vào danh sách. Mỗi video có ảnh xem trước, bấm vào ảnh là đổi hình nền ngay. "Bỏ khỏi danh sách" chỉ gỡ video đang chọn khỏi puwdesk, file gốc vẫn còn. Dùng bàn phím thì phím cách để chọn, Delete để bỏ, Esc để đóng cửa sổ. Muốn quay lại Floating Garden, bấm vào ảnh của nó ở phần Theme.

"Thêm thư mục..." đưa mọi file dùng được trong một thư mục vào danh sách một lượt, không tìm trong thư mục con và không đổi hình nền đang dùng. File có nội dung giống hệt một file đã có thì bị bỏ qua, kể cả khi khác tên. File thêm vào thư mục sau đó không tự vào danh sách, cần bấm thêm lại.

Video phát lặp, không tiếng, cắt từ giữa cho vừa màn hình mà không bị kéo giãn. App chỉ lưu đường dẫn chứ không sao chép video, nên hãy để file ở nguyên chỗ đã chọn. Nên dùng MP4 hoặc MKV mã hóa H.264. Codec phải được Windows hỗ trợ; Windows N cần cài Media Feature Pack. Bấm hủy ở hộp chọn video thì hình nền giữ nguyên. Hộp chọn chạy trên thread riêng nên cửa sổ cài đặt không bị khóa.

Phần Ảnh dùng giống hệt phần Video, nhận file `.jpg`, `.jpeg` và `.png`. Ảnh tự xoay theo hướng máy ảnh đã ghi. puwdesk chỉ vẽ ảnh một lần rồi nghỉ, nên ảnh gần như không tốn CPU hay GPU.

Ô "Kiểu hiển thị" ở phần Ảnh áp dụng cho mọi ảnh:

- Fill (mặc định): phủ kín màn hình, giữ tỉ lệ và cắt phần thừa.
- Fit: thấy trọn ảnh, chỗ trống là viền đen.
- Stretch: kéo ảnh phủ kín màn hình, có thể méo.
- Center: giữ kích thước gốc và đặt ở giữa. Ảnh nhỏ có viền đen, ảnh lớn bị cắt rìa.

Animation tạm dừng khi một cửa sổ phóng to hoặc toàn màn hình che kín màn hình, khi khóa máy hoặc khi tắt màn hình. Cửa sổ thường và menu chuột phải không làm cảnh dừng.

Animation chạy tối đa 60 FPS. Nhịp khung hình vẫn đều khi timer trễ nhẹ; app dùng timer độ chính xác cao của Windows và không đổi độ phân giải timer của toàn hệ thống. Video giữ nhịp khung hình của file gốc trong giới hạn này, không nội suy lên 60 FPS.

## Theme Floating Garden

Vườn nổi trên mây có ngày và đêm theo giờ Windows, mây trôi, thác nước và cây lá lay động. Chim, bướm và ong xuất hiện ngẫu nhiên. Chim đáp xuống cỏ, nhảy vài bước và mổ đất tìm sâu rồi mới bay đi. Ban đêm có đom đóm bay theo cụm và mờ đi khi chuột đến gần.

Bấm vào chim để nó bay đi. Chọc ong nhiều lần sẽ gọi cả bầy. Rung cây có cơ hội làm rơi một trong 100 món đồ, trong đó có vài món đùa dành cho người lớn. Đồ rơi kéo và ném được, để yên thì tự biến mất. Cây chỉ rung được tiếp khi món đồ trước đã mất.

Khi rung, cây nhún như lò xo và rụng vài chiếc lá. Gốc hoa, cụm lá và hai đầu dòng thác được làm mềm cạnh để hòa vào cảnh.

Hòn đảo bồng bềnh lên xuống, cây, hoa, đom đóm và đồ rơi đi theo đảo. Mây cắt từ tranh gốc trôi thành hai lớp xa và gần, phía xa có hai hòn đảo nhỏ. Ban đêm có sao lấp lánh, dải ngân hà, thỉnh thoảng có sao băng, hiếm hơn nữa là sao chổi. Mặt hồ phản chiếu trăng và gợn sóng.

Thời tiết tự đổi theo chu kỳ trên máy, không lấy dữ liệu qua mạng. Mỗi đợt quang, gió, mưa hay giông kéo dài 8 đến 20 phút rồi chuyển dần trong khoảng một phút. Gió làm cây cỏ nghiêng, lá bay và mây trôi nhanh hơn. Mưa làm trời xám lại, có vệt mưa và vòng gợn trên hồ, chim, bướm, ong và đom đóm đi trú. Giông có thêm tia chớp ở xa, trời chỉ sáng lên nhẹ và hai lần chớp cách nhau ít nhất 25 giây.

Tranh luôn vừa chiều cao màn hình và bám đáy, nên đảo không bị cắt ở 1080p, 2K, 4K hay màn siêu rộng. Màn rộng có thêm mây, trời trải ngang mà mây không bị kéo giãn. Khi bật Giảm chuyển động trong cài đặt của app, mây và đảo đứng yên, không có sao băng, không có mưa rơi hay chớp, trời chỉ tối đi khi mưa.

## Build

Cần Windows x64, Rust MSVC và Microsoft C++ Build Tools có Windows SDK.

App không nhúng tranh. Mỗi theme là một gói `.pdtheme` (texture nén BC7 kèm mipmap và shader đã biên dịch), app đọc từ thư mục `themes` cạnh `puwdesk.exe`. Cạnh mỗi gói có một ảnh `.png` cùng tên để xem trước trong cài đặt. Thiếu gói thì app báo lỗi, hình nền video và ảnh vẫn chạy.

Bản clone từ GitHub build và test được app ngay. Riêng gói theme cần tranh và shader gốc trong `assets/themes/`, phần này không có trong repo. `pack-theme` ghi gói vào `themes` cạnh file chạy nên `cargo run` thấy được luôn:

```powershell
cargo test --locked
cargo test --locked -p puwdesk_setup
cargo run --release --locked -p puwdesk_pack
cargo run --release --locked -- --preview --seconds 15
```

File chạy nằm ở `target/x86_64-pc-windows-msvc/release/puwdesk.exe`. Bản build liên kết CRT tĩnh. Chưa kiểm tra chạy trên một máy Windows cài mới hoàn toàn.

`scripts/package.ps1` đóng gói theme, chạy test, build bản release, kiểm tra DLL mà file chạy cần, rồi đặt trình cài đặt vào `dist/`. Mã nguồn trình cài đặt nằm trong `installer/`, công cụ đóng gói theme nằm trong `tools/pack-theme/`.

Xem thêm [phạm vi đưa lên GitHub](docs/github-content.md).

## Giấy phép

Mã nguồn dùng giấy phép [MIT](LICENSE). Giấy phép của các thư viện dùng kèm nằm trong [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) và thư mục `licenses/`.
