# Nội dung đưa lên GitHub

Source công khai gồm mã Rust, cấu hình Cargo, kiểm thử, script build, icon ứng dụng và README Việt/Anh. Giữ `Cargo.lock`, `THIRD_PARTY_NOTICES.md` và các giấy phép thư viện đang được Git theo dõi.

Các mục sau được `.gitignore` bỏ qua và giữ trên máy:

| Đường dẫn | Nội dung |
| --- | --- |
| `assets/themes/` | Hình theme, atlas đồ vật và shader của theme |
| `docs/assets/`, `docs/superpowers/`, `docs/releases/` | Ảnh tham chiếu, prompt, tài liệu thiết kế, kế hoạch nội bộ và note phát hành để chủ dự án copy khi đăng release |
| `target/`, `dist/`, `*.log`, `*.mp4` | Cache build, bản chạy, gói phát hành, log và video riêng; gói portable có thể tải riêng qua GitHub Releases |
| `.superpowers/`, `.gitnexus/`, `.codebase-memory/`, `.agents/`, `.codex/` | Dữ liệu công cụ và cấu hình agent cục bộ |
| `.env`, `.env.*`, `private/`, `*.pfx`, `*.p12`, `*.pem`, `*.key` | Biến môi trường riêng, khóa và chứng chỉ; `.env.example` được phép theo dõi |

Quy tắc `licenses/` hiện có ngăn thêm file chưa theo dõi trong thư mục đó. Các giấy phép đã được Git theo dõi vẫn nằm trong repo và cần cho bản đóng gói.

Máy build cần có `assets/themes/`; clone source công khai chưa build độc lập được. Người chạy bản portable không cần thư mục này vì tài nguyên đã nhúng vào `.exe`. Có thể trích xuất tài nguyên từ file chạy.

`.gitignore` không xóa dữ liệu trong lịch sử Git. Theme, ảnh tham chiếu và note phát hành đã có trong commit cũ; cần xử lý lịch sử trước khi công khai nếu muốn giữ kín các file đó. Phiên này không viết lại lịch sử hoặc push lên GitHub.
