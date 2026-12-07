<p align="center">
  <img src="assets/icon.png" width="112" alt="Biểu tượng puwdesk">
</p>

<h1 align="center">puwdesk</h1>

<p align="center">
  Hình nền động cho Windows, viết bằng Rust với Direct3D 11 và DirectComposition.<br>
  Phiên bản phát hành đầu tiên: <b>v1.0.1</b>.
</p>

<p align="center"><b>Tiếng Việt</b> · <a href="readme.en.md">English</a></p>

## Sử dụng

Chạy `puwdesk-setup-v<phiên bản>-x64.exe` để cài. Trình cài cho chọn thư mục, tạo lối tắt Start Menu và Desktop, bật chạy cùng Windows nếu muốn, và thêm mục gỡ cài đặt trong Settings → Apps. Cài vào Program Files sẽ hỏi quyền UAC; cài vào thư mục khác thì không. Khi gỡ, cài đặt người dùng ở `%LOCALAPPDATA%\PuwDesk` vẫn được giữ. Không muốn cài thì dùng bản portable `puwdesk-v<phiên bản>-x64.exe`, chạy thẳng.

Sau khi mở `puwdesk.exe`, nhấp phải icon ở khay hệ thống để mở cài đặt hoặc thoát. Có tiếng Việt, tiếng Anh và lựa chọn chạy cùng Windows, mặc định tắt.

Trong cài đặt, chọn theme Floating Garden hoặc chọn file `.mp4` làm hình nền. Video phát lặp, không tiếng, cắt giữa để vừa màn hình và giữ đúng tỷ lệ. App lưu đường dẫn, không sao chép video; hãy giữ file ở vị trí đã chọn. Nên dùng MP4/H.264. Codec phải được Windows hỗ trợ; Windows N cần Media Feature Pack.

Hủy hộp chọn video giữ nguyên hình nền hiện tại. Hộp chọn chạy trên thread riêng, không khóa cửa sổ cài đặt.

Animation tạm dừng khi có cửa sổ phóng to hoặc toàn màn hình che màn hình, khi khóa máy hoặc tắt màn hình. Cửa sổ thường và menu chuột phải vẫn cho cảnh chạy.

Khi chạy, animation giới hạn tối đa 60 FPS.
Lịch frame giữ nhịp khi timer trễ nhẹ; app dùng timer độ chính xác cao của Windows, không đổi độ phân giải timer toàn hệ thống.
Video giữ nhịp khung hình của file gốc trong giới hạn này, không nội suy lên 60 FPS.

## Theme Floating Garden

Vườn nổi trên mây có ngày đêm theo giờ Windows, mây trôi, thác nước và cây lá lay động. Chim, bướm, ong xuất hiện ngẫu nhiên; đom đóm ban đêm mờ đi theo cụm khi chuột đến gần.

Bấm vào chim để làm nó bay đi, chọc ong nhiều lần để gọi cả bầy. Rung cây có cơ hội rơi một trong 100 món đồ, gồm cả vật phẩm hài hước dành cho người lớn. Có thể kéo, ném đồ; đồ tự biến mất nếu để yên. Cây chỉ tương tác lại khi món đồ đã mất.

Cây nhún lò xo khi rung, kèm vài chiếc lá rơi nhẹ. Gốc hoa, cụm lá và hai đầu dòng nước được làm mềm để hòa vào cảnh.

Hòn đảo bồng bềnh lên xuống; cây, hoa, đom đóm và đồ rơi đi theo đảo. Mây cắt từ tranh gốc trôi thành hai lớp xa gần, kèm hai hòn đảo nhỏ phía xa. Ban đêm có sao lấp lánh, dải ngân hà, thỉnh thoảng sao băng, hiếm hơn là sao chổi. Hồ nước phản chiếu trăng và gợn sóng.

Tranh luôn vừa chiều cao màn hình và bám đáy, nên đảo không bị cắt ở 1080p, 2K, 4K hay màn siêu rộng. Màn rộng có thêm mây, trời trải ngang mà không kéo giãn mây. Khi bật giảm chuyển động trong Windows, mây và đảo đứng yên, không có sao băng.

## Build

Cần Windows x64, Rust MSVC và bộ công cụ C++/Windows SDK. Thư mục theme được giữ riêng; cần bổ sung `assets/themes/` trước khi build từ source.

```powershell
cargo test --locked
cargo run --locked -- --preview --seconds 15
cargo build --release --locked
```

File chạy nằm tại `target/x86_64-pc-windows-msvc/release/puwdesk.exe`. Bản build liên kết CRT tĩnh để người dùng không phải cài Visual C++ Redistributable. Việc chạy trên Windows sạch vẫn cần xác minh.

Để tạo cả bản portable và trình cài đặt trong `dist/`, chạy `scripts/package.ps1`.

Xem [phạm vi đưa lên GitHub](docs/github-content.md) và [giấy phép thư viện](THIRD_PARTY_NOTICES.md).
