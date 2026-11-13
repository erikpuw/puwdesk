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
    SettingsPause,
    OpenSettings,
    Exit,
    Close,
    Error,
    SaveFailed,
    LoadFailed,
}

pub fn text(key: TextKey, language: Language) -> &'static str {
    let pair = match key {
        TextKey::Title => ("puwdesk", "puwdesk"),
        TextKey::Language => ("Ngôn ngữ", "Language"),
        TextKey::Interaction => ("Tương tác với vườn", "Interact with the garden"),
        TextKey::ReducedMotion => ("Giảm chuyển động", "Reduce motion"),
        TextKey::StartWithWindows => (
            "Chạy cùng Windows (giữ ứng dụng ở thư mục này)",
            "Start with Windows (keep the app in this folder)",
        ),
        TextKey::StartupFailed => (
            "Không thể truy cập tùy chọn chạy cùng Windows.",
            "Could not access the Windows startup option.",
        ),
        TextKey::Hint => (
            "Hiệu ứng chỉ dừng khi có cửa sổ phóng to hoặc toàn màn hình. Cửa sổ thường và menu chuột phải không làm dừng.",
            "Animation pauses for maximized or fullscreen windows. Normal windows and context menus keep it running.",
        ),
        TextKey::SettingsPause => (
            "Mở cài đặt không làm dừng hiệu ứng.",
            "Opening settings does not pause animation.",
        ),
        TextKey::OpenSettings => ("Mở cài đặt", "Open settings"),
        TextKey::Exit => ("Thoát puwdesk", "Quit puwdesk"),
        TextKey::Close => ("Đóng cài đặt", "Close settings"),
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
