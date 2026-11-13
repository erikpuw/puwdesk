# puwdesk

PuwDesk là dự án hình nền động mới bằng Rust cho Windows. Cảnh đầu tiên là vườn nổi trên mây, với cây, cỏ, dây leo và các lớp mây phản ứng theo chuột.

![Mẫu hình vườn nổi trên mây](docs/assets/floating-garden-reference.png)

Mẫu trên đã được chọn làm hướng hình ảnh. Bản dựng sẽ giữ nét minh họa và bảng màu này, dùng tài nguyên tách lớp kết hợp shader để tạo chuyển động.

## Trạng thái

Đã có cảnh vườn minh họa tách lớp, phản ứng gió và hạt sáng theo chuột, icon ứng dụng, menu khay hệ thống và cài đặt Việt–Anh. Người dùng đã xác nhận ảnh vườn xuất hiện trên desktop. Tên ứng dụng là `puwdesk`; Vườn nổi trên mây / Floating Garden là tên theme.

Ứng dụng vẽ một khung hình tĩnh khi khởi động, rồi chỉ chạy chuyển động khi desktop trống. Cửa sổ ứng dụng thông thường làm animation dừng; widget không có thanh tiêu đề và không nhận focus được xem là một phần của desktop. Không đổi ảnh nền Windows đã lưu.

Bản DX12 ban đầu dùng RAM cao. Đo release trên Intel UHD: đỉnh private memory 230,64 MiB; giới hạn allocator giảm còn 180,53 MiB. Hai số đo đều chưa đạt mục tiêu 120 MiB. Phần render đang được tối ưu tiếp; chưa coi đây là bản phát hành ổn định. Chưa kiểm chứng Windows sạch, đa màn hình thật hoặc GPU counters.

## Chạy bản thử trên máy phát triển

```powershell
rtk cargo test --locked
rtk cargo run --locked -- --preview --seconds 15
rtk cargo run --locked -- --seconds 15
```

Lệnh thứ hai mở preview; lệnh thứ ba chạy wallpaper rồi tự thoát sau 15 giây. Bản release chạy mặc định dưới biểu tượng desktop và có icon ở khay hệ thống: nhấp trái để mở cài đặt, nhấp phải để mở menu Cài đặt / Thoát. Đóng cửa sổ cài đặt để giữ ứng dụng chạy nền. Thu nhỏ cả Task Manager và các cửa sổ khác khi kiểm tra chuyển động.

## Yêu cầu bản đầu

- Viết mới độc lập; không sửa hoặc chép mã, tài nguyên từ Deskland.
- Giao diện tiếng Việt và tiếng Anh.
- Chỉ chạy hiệu ứng khi desktop trống. Cửa sổ ứng dụng thông thường, cửa sổ phóng to, fullscreen và khóa máy đều làm cảnh dừng.
- Bám sát mẫu hình; thêm gió theo chuột, thị sai nhẹ và hạt sáng khi bấm vùng desktop trống.
- Gói portable Windows 10/11 x64: giải nén rồi chạy, không cần cài Visual C++ Redistributable hay runtime ứng dụng khác.

## Hướng kỹ thuật

Ứng dụng dùng Rust, Win32, wgpu và WGSL. Cảnh là minh họa 2D tách lớp; mesh và shader điều khiển chuyển động. Tài nguyên cảnh và bảng dịch được nhúng trong executable.

Bản phát hành MSVC sẽ liên kết tĩnh C runtime bằng `-C target-feature=+crt-static`. Trước khi phát hành phải kiểm tra DLL phụ thuộc và chạy thử trên Windows sạch bằng tài khoản thường, không có mạng. Máy build cần Rust và bộ công cụ C++/Windows SDK; máy người dùng không cần các công cụ đó.

Mức RAM và tải GPU sẽ được đo trên bản release. Chưa có kết quả để cam kết hiệu năng.

## Tài liệu

- [Thiết kế và điều kiện bàn giao](docs/superpowers/specs/2026-11-14-floating-garden-design.md)
- [Kế hoạch triển khai](docs/superpowers/plans/2026-11-14-floating-garden-implementation.md)
- [Ảnh mẫu đã chọn](docs/assets/floating-garden-reference.png)

Tham khảo kỹ thuật: [liên kết CRT trong Rust](https://doc.rust-lang.org/reference/linkage.html#static-and-dynamic-c-runtimes), [wgpu](https://wgpu.rs/).
