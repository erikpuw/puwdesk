use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Vi,
    En,
}
#[derive(Clone, Copy)]
pub enum TextKey {
    Title,
    Language,
    Interaction,
    ReducedMotion,
    StartWithWindows,
    StartupFailed,
    Hint,
    General,
    OpenSettings,
    Exit,
    Error,
    SaveFailed,
    LoadFailed,
    Theme,
    Video,
    AddVideo,
    RemoveVideo,
    NoVideos,
    InUse,
    FileMissing,
    NoPreview,
    VideoFailed,
    ThemeMissing,
}

pub fn text(key: TextKey, language: Language) -> &'static str {
    let pair = match key {
        TextKey::Title => ("puwdesk", "puwdesk"),
        TextKey::Language => ("Ngôn ngữ", "Language"),
        TextKey::General => ("Chung", "General"),
        TextKey::Theme => ("Theme", "Theme"),
        TextKey::Video => ("Video", "Video"),
        TextKey::AddVideo => ("Thêm video...", "Add video..."),
        TextKey::RemoveVideo => ("Bỏ khỏi danh sách", "Remove from list"),
        TextKey::InUse => ("Đang dùng", "In use"),
        TextKey::FileMissing => ("Không tìm thấy file", "File not found"),
        TextKey::NoPreview => ("Không có ảnh xem trước", "No preview"),
        TextKey::NoVideos => (
            "Thêm file .mp4 hoặc .mkv để làm hình nền",
            "Add an .mp4 or .mkv file to use as wallpaper",
        ),
        TextKey::ThemeMissing => (
            "Không nạp được theme. Cài lại puwdesk, hoặc giữ thư mục themes cạnh puwdesk.exe. Vẫn dùng được hình nền video.",
            "Could not load the theme. Reinstall puwdesk, or keep the themes folder next to puwdesk.exe. Video wallpapers still work.",
        ),
        TextKey::VideoFailed => (
            "Không mở được video. Dùng file MP4 hoặc MKV (H.264) mà Windows hỗ trợ; kiểm tra file và codec hệ thống.",
            "Could not open the video. Use an MP4 or MKV (H.264) file supported by Windows; check the file and system codecs.",
        ),
        TextKey::Interaction => ("Tương tác với vườn", "Interact with the garden"),
        TextKey::ReducedMotion => ("Giảm chuyển động", "Reduce motion"),
        TextKey::StartWithWindows => ("Chạy cùng Windows", "Start with Windows"),
        TextKey::StartupFailed => (
            "Không thể truy cập tùy chọn chạy cùng Windows.",
            "Could not access the Windows startup option.",
        ),
        TextKey::Hint => (
            "Hình nền tạm dừng khi có cửa sổ phóng to hoặc toàn màn hình.",
            "The wallpaper pauses for maximized or fullscreen windows.",
        ),
        TextKey::OpenSettings => ("Mở cài đặt", "Open settings"),
        TextKey::Exit => ("Thoát puwdesk", "Quit puwdesk"),
        TextKey::Error => ("puwdesk", "puwdesk"),
        TextKey::SaveFailed => (
            "Không thể lưu cài đặt. Tệp cũ được giữ nguyên; thay đổi chỉ áp dụng cho phiên này.",
            "Could not save settings. The previous file is preserved; changes apply to this session only.",
        ),
        TextKey::LoadFailed => (
            "Không đọc được cài đặt. Tệp cũ được giữ nguyên; ứng dụng dùng cài đặt mặc định.",
            "Could not load settings. The previous file is preserved; defaults are used for this session.",
        ),
    };
    match language {
        Language::Vi => pair.0,
        Language::En => pair.1,
    }
}
