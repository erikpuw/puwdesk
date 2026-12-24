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
    FishingIsland,
    IslandInteraction,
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
    Image,
    AddVideo,
    AddImage,
    AddFolder,
    EmptyFolder,
    NothingNew,
    RemoveFile,
    NoVideos,
    NoImages,
    PictureFit,
    FitFill,
    FitWhole,
    FitStretch,
    FitCenter,
    InUse,
    FileMissing,
    NoPreview,
    VideoFailed,
    ImageFailed,
    ThemeMissing,
    Version,
    WindowsWallpaper,
    WindowsWallpaperNote,
}

pub fn text(key: TextKey, language: Language) -> &'static str {
    let pair = match key {
        TextKey::Title => ("puwdesk", "puwdesk"),
        TextKey::Language => ("Ngôn ngữ", "Language"),
        TextKey::General => ("Chung", "General"),
        TextKey::Theme => ("Theme", "Theme"),
        TextKey::Video => ("Video", "Video"),
        TextKey::Image => ("Hình nền", "Pictures"),
        TextKey::AddVideo => ("Thêm video...", "Add video..."),
        TextKey::AddImage => ("Thêm ảnh...", "Add picture..."),
        TextKey::AddFolder => ("Thêm thư mục...", "Add folder..."),
        TextKey::EmptyFolder => (
            "Thư mục này không có file nào dùng được. puwdesk không tìm trong thư mục con.",
            "This folder has no files puwdesk can use here. Subfolders are not searched.",
        ),
        TextKey::NothingNew => (
            "Mọi file dùng được trong thư mục này đã có trong danh sách.",
            "Every usable file in this folder is already on the list.",
        ),
        TextKey::RemoveFile => ("Bỏ khỏi danh sách", "Remove from list"),
        TextKey::InUse => ("Đang dùng", "In use"),
        TextKey::FileMissing => ("Không tìm thấy file", "File not found"),
        TextKey::NoPreview => ("Không có ảnh xem trước", "No preview"),
        TextKey::NoVideos => (
            "Thêm file .mp4 hoặc .mkv để làm hình nền",
            "Add an .mp4 or .mkv file to use as wallpaper",
        ),
        TextKey::NoImages => (
            "Thêm file .jpg hoặc .png để làm hình nền",
            "Add a .jpg or .png file to use as wallpaper",
        ),
        TextKey::PictureFit => ("Kiểu hiển thị", "Display"),
        TextKey::FitFill => ("Fill (lấp đầy)", "Fill"),
        TextKey::FitWhole => ("Fit (vừa khung)", "Fit"),
        TextKey::FitStretch => ("Stretch (kéo giãn)", "Stretch"),
        TextKey::FitCenter => ("Center (giữa)", "Center"),
        TextKey::ThemeMissing => (
            "Không nạp được theme. Cài lại puwdesk, hoặc giữ thư mục themes cạnh puwdesk.exe. Vẫn dùng được hình nền video và ảnh.",
            "Could not load the theme. Reinstall puwdesk, or keep the themes folder next to puwdesk.exe. Video and picture wallpapers still work.",
        ),
        TextKey::VideoFailed => (
            "Không mở được video. Dùng file MP4 hoặc MKV (H.264) mà Windows hỗ trợ; kiểm tra file và codec hệ thống.",
            "Could not open the video. Use an MP4 or MKV (H.264) file supported by Windows; check the file and system codecs.",
        ),
        TextKey::ImageFailed => (
            "Không mở được ảnh. Dùng file JPG hoặc PNG và kiểm tra file còn ở chỗ cũ.",
            "Could not open the picture. Use a JPG or PNG file and check that it is still in place.",
        ),
        TextKey::Interaction => ("Tương tác với vườn", "Interact with the garden"),
        TextKey::FishingIsland => ("Câu cá", "Fishing Island"),
        TextKey::IslandInteraction => ("Tương tác với đảo", "Interact with the island"),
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
        TextKey::Version => ("Phiên bản", "Version"),
        TextKey::WindowsWallpaper => ("Hình nền Windows hiện tại", "Current Windows wallpaper"),
        TextKey::WindowsWallpaperNote => (
            "Khi thoát puwdesk, màn hình sẽ quay về hình nền này.",
            "When puwdesk closes, the desktop returns to this wallpaper.",
        ),
    };
    match language {
        Language::Vi => pair.0,
        Language::En => pair.1,
    }
}
