# Nội dung đưa lên GitHub

[English](github-content.en.md)

Source công khai gồm mã Rust (cả trình cài đặt trong `installer/`), cấu hình Cargo, kiểm thử, script build, icon ứng dụng, README sáu ngôn ngữ, `CONTRIBUTING.md`, `SECURITY.md` và thư mục `.github/` (mẫu issue, tự build và chạy test trên GitHub). Giữ `Cargo.lock`, `THIRD_PARTY_NOTICES.md` và các giấy phép thư viện đang được Git theo dõi.

Các mục sau được `.gitignore` bỏ qua và giữ trên máy:

| Đường dẫn | Nội dung |
| --- | --- |
| `assets/themes/` | Hình theme, atlas đồ vật và shader của theme |
| `tools/pack-theme/`, `scripts/build-sky-assets.py` | Công cụ dựng và đóng gói theme; công cụ đóng gói là workspace Cargo riêng nên app build được khi thiếu nó |
| `assets/pictures/` | Ảnh có sẵn trong tab Hình nền ở lần dùng đầu tiên |
| `docs/assets/`, `docs/superpowers/`, `docs/releases/` | Ảnh tham chiếu, prompt, tài liệu thiết kế, kế hoạch nội bộ và note phát hành để chủ dự án copy khi đăng release |
| `target/`, `dist/`, `*.log`, `*.mp4` | Cache build, bản chạy, gói phát hành, log và video riêng; trình cài đặt được đăng riêng qua GitHub Releases |
| `.superpowers/`, `.gitnexus/`, `.codebase-memory/`, `.agents/`, `.codex/` | Dữ liệu công cụ và cấu hình agent cục bộ |
| `.env`, `.env.*`, `private/`, `*.pfx`, `*.p12`, `*.pem`, `*.key` | Biến môi trường riêng, khóa và chứng chỉ, trong đó `private/theme.key` là khóa mã hóa gói theme; `.env.example` được phép theo dõi |

Quy tắc `licenses/` hiện có ngăn thêm file chưa theo dõi trong thư mục đó. Các giấy phép đã được Git theo dõi vẫn nằm trong repo và cần cho bản đóng gói.

Clone source công khai build và test được app. `scripts/package.ps1` chỉ chạy được trên máy có `tools/pack-theme`, `assets/themes/` và `assets/pictures/`. Người dùng nhận gói `.pdtheme` đã nén và mã hóa AES-256-GCM kèm một ảnh xem trước `.png` qua bản cài. Khóa lấy từ `private/theme.key` lúc build và nằm trong `puwdesk.exe`, nên ai mổ xẻ app vẫn có thể lần ra; bản build từ source công khai không có khóa này và không mở được gói phát hành. README chỉ dùng năm ảnh chụp màn hình trong `docs/images/`: mỗi theme một ảnh thu nhỏ và cửa sổ cài đặt bằng hai ngôn ngữ. Mask va chạm ở `src/themes/floating_garden/*.bin` là dữ liệu suy ra từ tranh (bóng 16×16 của đồ rơi, 256×144 của cây). `src/themes/fishing_island/hit-masks.bin` và `sprites.txt` cũng vậy: bóng và vị trí của từng hình trong atlas. Các file này được đưa lên repo để app build không cần tranh.

Lịch sử Git của `main` đã được lọc: không commit nào chứa tranh và shader của theme, `docs/assets/`, `docs/releases/` hay `docs/superpowers/`. Repo chỉ dùng một nhánh `main`.
