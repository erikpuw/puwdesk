# Nội dung đưa lên GitHub

Source công khai gồm mã Rust (cả trình cài đặt trong `installer/`), cấu hình Cargo, kiểm thử, script build, icon ứng dụng và README Việt/Anh. Giữ `Cargo.lock`, `THIRD_PARTY_NOTICES.md` và các giấy phép thư viện đang được Git theo dõi.

Các mục sau được `.gitignore` bỏ qua và giữ trên máy:

| Đường dẫn | Nội dung |
| --- | --- |
| `assets/themes/` | Hình theme, atlas đồ vật và shader của theme |
| `docs/assets/`, `docs/superpowers/`, `docs/releases/` | Ảnh tham chiếu, prompt, tài liệu thiết kế, kế hoạch nội bộ và note phát hành để chủ dự án copy khi đăng release |
| `target/`, `dist/`, `*.log`, `*.mp4` | Cache build, bản chạy, gói phát hành, log và video riêng; bản portable và trình cài đặt được đăng riêng qua GitHub Releases |
| `.superpowers/`, `.gitnexus/`, `.codebase-memory/`, `.agents/`, `.codex/` | Dữ liệu công cụ và cấu hình agent cục bộ |
| `.env`, `.env.*`, `private/`, `*.pfx`, `*.p12`, `*.pem`, `*.key` | Biến môi trường riêng, khóa và chứng chỉ; `.env.example` được phép theo dõi |

Quy tắc `licenses/` hiện có ngăn thêm file chưa theo dõi trong thư mục đó. Các giấy phép đã được Git theo dõi vẫn nằm trong repo và cần cho bản đóng gói.

Clone source công khai build và test được app. Chỉ bước đóng gói theme (`tools/pack-theme`) mới cần `assets/themes/`. Người dùng nhận gói `.pdtheme` đã nén kèm một ảnh xem trước `.png` qua bản cài hoặc zip portable; dữ liệu trong gói vẫn trích xuất được. Mask va chạm ở `src/themes/floating_garden/*.bin` là dữ liệu suy ra từ tranh (bóng 16×16 của đồ rơi, 256×144 của cây), được đưa lên repo để app build không cần tranh.

Lịch sử Git của nhánh `master` đã được lọc: không commit nào chứa `assets/themes/`, `docs/assets/`, `docs/releases/` hay `docs/superpowers/`. Nhánh `backup/before-cleanup` còn giữ lịch sử cũ có các file này, nên chỉ push `master` (không dùng `git push --all`).
