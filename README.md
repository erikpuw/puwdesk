# puwdesk

puwdesk là dự án hình nền động mới bằng Rust cho Windows. Cảnh đầu tiên là vườn nổi trên mây, với cây, cỏ, dây leo và các lớp mây phản ứng theo chuột.

![Mẫu hình vườn nổi trên mây](docs/assets/floating-garden-reference.png)

Mẫu trên đã được chọn làm hướng hình ảnh. Bản dựng sẽ giữ nét minh họa và bảng màu này, dùng tài nguyên tách lớp kết hợp shader để tạo chuyển động.

## Trạng thái

Đã có cảnh vườn minh họa tách lớp, phản ứng gió và hạt sáng theo chuột, icon ứng dụng, menu khay hệ thống và cài đặt Việt–Anh. Người dùng đã xác nhận ảnh vườn xuất hiện trên desktop. Tên ứng dụng là `puwdesk`; Vườn nổi trên mây / Floating Garden là tên theme.

Ứng dụng vẽ khung hình đầu khi khởi động. Animation chỉ dừng khi cửa sổ phóng to hoặc fullscreen che màn hình, khóa máy hoặc tắt màn hình. Cửa sổ thường, cài đặt, widget và menu chuột phải không làm dừng. Không đổi ảnh nền Windows đã lưu.

Mây xa và mây gần tự trôi theo thời gian với tốc độ khác nhau, kể cả khi chuột đứng yên. Từng tia nắng sáng lên rồi dịu xuống lệch nhịp phía sau cây và đảo. Chuột chỉ bổ sung tương tác nhẹ; tùy chọn giảm chuyển động dừng phần chuyển động nền này.

Đất và đá là lớp tĩnh riêng, không nhận biến dạng gió hoặc thị sai chuột. Lá, dây leo và hoa được vẽ bằng sprite tách nền, có điểm neo giữ nguyên khi đón luồng gió. Chim thỉnh thoảng bay ghé; bướm và ong có pha bay tới, đậu rồi rời đi. Khi đậu, ong theo đúng vị trí bông hoa đang lay. Bộ nhận click có luồng riêng để khởi tạo đồ họa hoặc gọi accessibility không chặn hook chuột.

Bướm quay đầu theo hướng bay khi rời hoa. Hồ nhỏ trên bậc cỏ có bờ đá và rãnh tràn nối xuống thác. Miệng thác khớp cửa tràn trong ảnh; dòng nước hẹp dần khi rơi và được mây phía trước che khuất. Thác dùng shader trong cùng lượt vẽ sprite. Giảm chuyển động giữ nước tĩnh.

Chim, bướm và ong có lịch xuất hiện ngẫu nhiên độc lập. Mỗi lần mở ứng dụng lấy seed mới; sau mỗi lượt bay/đậu, mỗi con chọn khoảng chờ tiếp theo. Thời gian chờ chỉ tiến khi cảnh đang chạy, nên quay lại sau fullscreen không tạo một loạt lượt bay bù.

Cảnh lấy giờ địa phương từ Windows: chuyển sáng/tối êm quanh 6 giờ và 18 giờ, đêm hiện trăng và nền trời riêng. Đất, cây, hoa và nước đổi sang màu đêm; chim, bướm, ong ẩn vào ban đêm. Có 12 đốm đom đóm nhỏ quanh tán cây và cụm hoa, bay chậm và lấp lánh lệch nhịp. Giảm chuyển động ẩn đom đóm. Đồng hồ được đọc tối đa mỗi giây khi cảnh chạy và cập nhật khi resume; không đánh thức renderer đang pause. Không đổi giờ hoặc múi giờ Windows.

Đưa chuột gần một cụm đom đóm làm cụm đó mờ đi; rời khu vực thì chúng hiện lại. Các cụm ở xa vẫn sáng.

## Nghịch vườn

Bấm chim đang hiện để chim bay đi. Chọc ong nhiều lần trong thời gian ngắn sẽ gọi một bầy nhỏ bay quanh con trỏ rồi tản đi. Bấm cây làm cây rung; mỗi lần có thể rơi đồ hoặc không. Bộ rơi có 100 hình, gồm đồ công nghệ, thức ăn, thú vật, quần áo và đồ chơi; gói mì Hảo Hảo được vẽ lại theo phong cách vườn.

Chỉ có một món mỗi lần. Khi món còn trên cảnh, cây khóa tương tác. Giữ chuột trái trên món để kéo, thả khi đang di chuyển để ném; chạm nhẹ làm món nảy lên. Món bị bỏ yên 30 giây sẽ mờ rồi mất, chạm lại đặt lại thời gian chờ. Ném khỏi cảnh cũng dọn món và mở lại cây. Thời gian này chỉ tiến khi animation chạy.

Trong cài đặt có ô **Chạy cùng Windows**, mặc định tắt nếu chưa đăng ký. Bật để chạy khi tài khoản hiện tại đăng nhập; tắt để gỡ đăng ký. Ứng dụng không yêu cầu quyền admin. Giữ executable ở thư mục cố định sau khi bật; nếu chuyển thư mục, bật lại tùy chọn từ vị trí mới. Trạng thái được đọc trực tiếp từ mục startup của Windows.

Bản render hiện tại dùng Direct3D 11 và DirectComposition của Windows. Đo ngắn 5 giây trên Intel UHD, một màn hình 1920×1080: khung hình đầu khoảng 475 ms, đỉnh private memory 96,71 MiB, working set 99,29 MiB. Bản DX12 trước đó đạt 230,64 MiB private memory trong phép đo khởi tạo. Các số này chưa thay thế kiểm tra chạy ổn định 5 phút, độ trễ khung hình hoặc tải GPU. Chưa kiểm chứng Windows sạch hay đa màn hình thật.

## Chạy bản thử trên máy phát triển

```powershell
rtk cargo test --locked
rtk cargo run --locked -- --preview --seconds 15
rtk cargo run --locked -- --seconds 15
```

Lệnh thứ hai mở preview; lệnh thứ ba chạy wallpaper rồi tự thoát sau 15 giây. Bản release chạy dưới biểu tượng desktop và có icon ở khay hệ thống: nhấp trái mở cài đặt, nhấp phải mở menu Cài đặt / Thoát. Khi thử chuyển động, khôi phục hoặc thu nhỏ các cửa sổ đang phóng to/fullscreen.

## Yêu cầu bản đầu

- Viết mới độc lập; không sửa hoặc chép mã, tài nguyên từ Deskland.
- Giao diện tiếng Việt và tiếng Anh.
- Dừng khi có cửa sổ phóng to/fullscreen, khóa máy hoặc tắt màn hình. Cửa sổ thường và menu chuột phải vẫn cho hiệu ứng chạy.
- Bám sát mẫu hình; thêm gió theo chuột, thị sai nhẹ và hạt sáng khi bấm vùng desktop trống.
- Gói portable Windows 10/11 x64: giải nén rồi chạy, không cần cài Visual C++ Redistributable hay runtime ứng dụng khác.

## Hướng kỹ thuật

Mỗi theme có vùng mã và tài nguyên riêng. Floating Garden nằm tại `src/themes/floating_garden/`, ảnh và shader tại `assets/themes/floating-garden/`, kiểm thử tại `tests/floating_garden/`. Module theme khai báo các tài nguyên cần nhúng; renderer đọc khai báo này. Tích hợp desktop, cài đặt, tray và tên `puwdesk` thuộc phần lõi ứng dụng.

Thư mục `assets/themes/` được giữ riêng trên máy build và bỏ qua trong Git. Khi lấy source từ GitHub, cần bổ sung thư mục này trước khi chạy Cargo; source công khai chưa thể build độc lập. Bản portable đã nhúng tài nguyên nên người dùng không cần chép thêm theme. Các commit cũ vẫn chứa tài nguyên đã từng được theo dõi; commit loại khỏi Git không xóa lịch sử đó.

Ứng dụng dùng Rust, Win32, Direct3D 11, DirectComposition và HLSL. Cảnh là minh họa 2D tách lớp; shader điều khiển chuyển động. Texture và thiết bị đồ họa được dùng chung giữa các màn hình. Tài nguyên cảnh và bảng dịch được nhúng trong executable. Không dùng WebGL2, WebView2 hoặc trình duyệt để chạy cảnh.

Bản phát hành MSVC sẽ liên kết tĩnh C runtime bằng `-C target-feature=+crt-static`. Trước khi phát hành phải kiểm tra DLL phụ thuộc và chạy thử trên Windows sạch bằng tài khoản thường, không có mạng. Máy build cần Rust và bộ công cụ C++/Windows SDK; máy người dùng không cần các công cụ đó.

Giải nén gói portable rồi mở `puwdesk.exe`. Bản build liên kết CRT tĩnh và có công cụ kiểm tra import DLL. Việc chạy trên Windows sạch không cài Visual C++ Redistributable vẫn là bước xác minh còn thiếu trước phát hành ổn định.

## Tài liệu

- [Thiết kế và điều kiện bàn giao](docs/superpowers/specs/2026-11-14-floating-garden-design.md)
- [Kế hoạch triển khai](docs/superpowers/plans/2026-11-14-floating-garden-implementation.md)
- [Ảnh mẫu đã chọn](docs/assets/floating-garden-reference.png)

Giấy phép thư viện: [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). Tham khảo kỹ thuật: [liên kết CRT trong Rust](https://doc.rust-lang.org/reference/linkage.html#static-and-dynamic-c-runtimes).

Tài nguyên và prompt tách lớp: [garden-layers.md](docs/assets/garden-layers.md).

Tài nguyên mini game: [garden-loot.md](docs/assets/garden-loot.md).
