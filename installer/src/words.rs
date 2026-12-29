//! Everything the installer says.

use crate::language::Words;

/// How the elevated copy is told the language.
pub const FLAG: Words = [
    "--vi",
    "--en",
    "--zh",
    "--ko",
    "--ja",
    "--th",
];
pub const ABOUT: Words = [
    "Trình cài đặt hình nền động cho Windows",
    "Installer for a live wallpaper on Windows",
    "Windows 动态壁纸安装程序",
    "Windows용 라이브 배경 화면 설치 프로그램",
    "Windows 用ライブ壁紙のインストーラー",
    "ตัวติดตั้งวอลเปเปอร์เคลื่อนไหวสำหรับ Windows",
];
pub const UNINSTALL_TITLE: Words = [
    "Gỡ cài đặt puwdesk khỏi máy tính này",
    "Uninstall puwdesk from this computer",
    "从此电脑卸载 puwdesk",
    "이 컴퓨터에서 puwdesk 제거",
    "このパソコンから puwdesk をアンインストール",
    "ถอนการติดตั้ง puwdesk ออกจากคอมพิวเตอร์นี้",
];
pub const INSTALL_DIR: Words = [
    "Thư mục cài đặt",
    "Installation folder",
    "安装文件夹",
    "설치 폴더",
    "インストール先フォルダー",
    "โฟลเดอร์ติดตั้ง",
];
pub const FOLDER: Words = [
    "Thư mục",
    "Folder",
    "文件夹",
    "폴더",
    "フォルダー",
    "โฟลเดอร์",
];
pub const BROWSE: Words = [
    "Chọn thư mục…",
    "Browse…",
    "浏览…",
    "찾아보기…",
    "参照…",
    "เลือกโฟลเดอร์…",
];
pub const PICK_DIR: Words = [
    "Chọn thư mục cài đặt puwdesk",
    "Choose puwdesk installation folder",
    "选择 puwdesk 安装文件夹",
    "puwdesk 설치 폴더 선택",
    "puwdesk のインストール先フォルダーを選択",
    "เลือกโฟลเดอร์ติดตั้ง puwdesk",
];
pub const START_WITH_WINDOWS: Words = [
    "Chạy cùng Windows",
    "Start with Windows",
    "随 Windows 启动",
    "Windows 시작 시 실행",
    "Windows と同時に起動",
    "เริ่มพร้อม Windows",
];
pub const START_MENU: Words = [
    "Tạo lối tắt trong Start Menu",
    "Create Start Menu shortcut",
    "创建开始菜单快捷方式",
    "시작 메뉴에 바로 가기 만들기",
    "スタートメニューにショートカットを作成",
    "สร้างทางลัดในเมนูเริ่ม",
];
pub const DESKTOP: Words = [
    "Tạo lối tắt ngoài Desktop",
    "Create Desktop shortcut",
    "创建桌面快捷方式",
    "바탕 화면에 바로 가기 만들기",
    "デスクトップにショートカットを作成",
    "สร้างทางลัดบนเดสก์ท็อป",
];
pub const LAUNCH: Words = [
    "Mở puwdesk sau khi cài xong",
    "Launch puwdesk after installation",
    "安装完成后打开 puwdesk",
    "설치 후 puwdesk 실행",
    "インストール後に puwdesk を起動",
    "เปิด puwdesk หลังติดตั้งเสร็จ",
];
pub const CHANGES: Words = [
    "Quyền & thay đổi trên máy",
    "Permissions & system changes",
    "权限与系统更改",
    "권한 및 시스템 변경 사항",
    "権限とシステムへの変更",
    "สิทธิ์และการเปลี่ยนแปลงระบบ",
];
pub const UAC_GRANTED: Words = [
    "• Quyền quản trị (UAC): Đã cấp",
    "• Administrator (UAC): Granted",
    "• 管理员权限 (UAC)：已授予",
    "• 관리자 권한(UAC): 허용됨",
    "• 管理者権限 (UAC): 許可済み",
    "• สิทธิ์ผู้ดูแลระบบ (UAC): ได้รับแล้ว",
];
pub const UAC_ASKS: Words = [
    "• Quyền quản trị (UAC): Sẽ hỏi khi ghi vào thư mục hệ thống",
    "• Administrator (UAC): Will prompt to write the system folder",
    "• 管理员权限 (UAC)：写入系统文件夹时会询问",
    "• 관리자 권한(UAC): 시스템 폴더에 쓸 때 확인합니다",
    "• 管理者権限 (UAC): システムフォルダーに書き込むときに確認します",
    "• สิทธิ์ผู้ดูแลระบบ (UAC): ระบบจะขออนุญาตเมื่อเขียนไฟล์ลงโฟลเดอร์ระบบ",
];
pub const UAC_NOT_NEEDED: Words = [
    "• Quyền quản trị (UAC): Không cần (cài trong thư mục người dùng)",
    "• Administrator (UAC): Not required (user folder install)",
    "• 管理员权限 (UAC)：不需要（安装在用户文件夹）",
    "• 관리자 권한(UAC): 필요 없음(사용자 폴더에 설치)",
    "• 管理者権限 (UAC): 不要 (ユーザーフォルダーにインストール)",
    "• สิทธิ์ผู้ดูแลระบบ (UAC): ไม่จำเป็น (ติดตั้งในโฟลเดอร์ผู้ใช้)",
];
pub const ADDS_STARTUP: Words = [
    "• Thêm puwdesk vào danh sách khởi động của Windows (không cần UAC)",
    "• Adds puwdesk to Windows startup (no UAC needed)",
    "• 将 puwdesk 添加到 Windows 启动项（无需 UAC）",
    "• puwdesk를 Windows 시작 프로그램에 추가합니다(UAC 불필요)",
    "• puwdesk を Windows のスタートアップに追加します (UAC 不要)",
    "• เพิ่ม puwdesk ในรายการเริ่มพร้อม Windows (ไม่ต้องใช้ UAC)",
];
pub const NO_STARTUP: Words = [
    "• Không tự khởi động cùng Windows",
    "• puwdesk will not start with Windows",
    "• 不随 Windows 启动",
    "• Windows 시작 시 실행하지 않습니다",
    "• Windows と同時には起動しません",
    "• puwdesk จะไม่เริ่มพร้อม Windows",
];
pub const REGISTERS: Words = [
    "• Đăng ký gỡ cài đặt trong Windows Settings -> Apps",
    "• Registers uninstall entry in Windows Settings -> Apps",
    "• 在 Windows 设置 -> 应用中登记卸载项",
    "• Windows 설정 -> 앱에 제거 항목을 등록합니다",
    "• Windows の設定 -> アプリにアンインストール項目を登録します",
    "• เพิ่มรายการสำหรับถอนการติดตั้งใน Windows Settings -> Apps",
];
pub const REMOVES: Words = [
    "• Tắt puwdesk, xoá mục khởi động, lối tắt và mục Settings -> Apps",
    "• Stops puwdesk, removes startup entry, shortcuts and Settings -> Apps entry",
    "• 关闭 puwdesk，删除启动项、快捷方式和设置 -> 应用中的条目",
    "• puwdesk를 종료하고 시작 항목, 바로 가기, 설정 -> 앱 항목을 삭제합니다",
    "• puwdesk を終了し、スタートアップ、ショートカット、アプリ一覧の項目を削除します",
    "• ปิด puwdesk ลบรายการเริ่มพร้อม Windows ทางลัด และรายการใน Settings -> Apps",
];
pub const KEEPS: Words = [
    "• Giữ nguyên cài đặt người dùng tại %LOCALAPPDATA%\\PuwDesk",
    "• Keeps user settings in %LOCALAPPDATA%\\PuwDesk",
    "• 保留 %LOCALAPPDATA%\\PuwDesk 中的用户设置",
    "• %LOCALAPPDATA%\\PuwDesk의 사용자 설정은 그대로 둡니다",
    "• %LOCALAPPDATA%\\PuwDesk のユーザー設定は残します",
    "• เก็บการตั้งค่าผู้ใช้ไว้ที่ %LOCALAPPDATA%\\PuwDesk",
];
pub const UNSIGNED: Words = [
    "Bản cài đặt chưa có chữ ký số (Unsigned) · Chỉ tải từ github.com/erikpuw/puwdesk",
    "Unsigned installer build · Download only from github.com/erikpuw/puwdesk",
    "安装程序未经数字签名 · 请仅从 github.com/erikpuw/puwdesk 下载",
    "디지털 서명이 없는 설치 파일 · github.com/erikpuw/puwdesk에서만 받으세요",
    "デジタル署名のないインストーラー · 入手は github.com/erikpuw/puwdesk からのみ",
    "ตัวติดตั้งไม่มีลายเซ็นดิจิทัล · ดาวน์โหลดจาก github.com/erikpuw/puwdesk เท่านั้น",
];
pub const INSTALL: Words = [
    "Cài đặt",
    "Install",
    "安装",
    "설치",
    "インストール",
    "ติดตั้ง",
];
pub const UNINSTALL: Words = [
    "Gỡ cài đặt",
    "Uninstall",
    "卸载",
    "제거",
    "アンインストール",
    "ถอนการติดตั้ง",
];
pub const CLOSE: Words = [
    "Hủy",
    "Cancel",
    "取消",
    "취소",
    "キャンセル",
    "ยกเลิก",
];
pub const FINISH: Words = [
    "Hoàn tất",
    "Finish",
    "完成",
    "마침",
    "完了",
    "เสร็จสิ้น",
];
pub const INSTALLING: Words = [
    "Đang cài đặt…",
    "Installing…",
    "正在安装…",
    "설치 중…",
    "インストール中…",
    "กำลังติดตั้ง…",
];
pub const UNINSTALLING: Words = [
    "Đang gỡ…",
    "Uninstalling…",
    "正在卸载…",
    "제거 중…",
    "アンインストール中…",
    "กำลังถอนการติดตั้ง…",
];
pub const INSTALL_WAIT: Words = [
    "Đang cài đặt puwdesk, vui lòng chờ…",
    "Installing puwdesk, please wait…",
    "正在安装 puwdesk，请稍候…",
    "puwdesk를 설치하고 있습니다. 잠시 기다려 주세요…",
    "puwdesk をインストールしています。お待ちください…",
    "กำลังติดตั้ง puwdesk โปรดรอสักครู่…",
];
pub const UNINSTALL_WAIT: Words = [
    "Đang gỡ cài đặt puwdesk, vui lòng chờ…",
    "Uninstalling puwdesk, please wait…",
    "正在卸载 puwdesk，请稍候…",
    "puwdesk를 제거하고 있습니다. 잠시 기다려 주세요…",
    "puwdesk をアンインストールしています。お待ちください…",
    "กำลังถอนการติดตั้ง puwdesk โปรดรอสักครู่…",
];
/// `{app}` is the name and version, `{}` the folder.
pub const INSTALLED: Words = [
    "Đã cài đặt thành công {app} tại {}",
    "{app} installed to {}",
    "{app} 已安装到 {}",
    "{app} 설치 완료: {}",
    "{app} を {} にインストールしました",
    "ติดตั้ง {app} ใน {} แล้ว",
];
pub const UNINSTALLED: Words = [
    "Đã gỡ cài đặt puwdesk khỏi máy.",
    "puwdesk has been uninstalled.",
    "puwdesk 已卸载。",
    "puwdesk를 제거했습니다.",
    "puwdesk をアンインストールしました。",
    "ถอนการติดตั้ง puwdesk แล้ว",
];
/// `{}` is the reason Windows gave.
pub const UAC_REFUSED: Words = [
    "Đã huỷ xin quyền quản trị (UAC): {}",
    "UAC elevation cancelled: {}",
    "已取消管理员权限请求 (UAC)：{}",
    "관리자 권한 요청이 취소되었습니다(UAC): {}",
    "管理者権限の要求がキャンセルされました (UAC): {}",
    "การขอสิทธิ์ผู้ดูแลระบบ (UAC) ถูกยกเลิก: {}",
];
