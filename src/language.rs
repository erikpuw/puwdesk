//! The languages of the app; the installer compiles this file too.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Vi,
    En,
    Zh,
    Ko,
    Ja,
    Th,
    Es,
    Pt,
    De,
    Ru,
    Fr,
}
/// One text in every language, in the order of `Language::ALL`.
pub type Words = [&'static str; Language::ALL.len()];
impl Language {
    pub const ALL: [Self; 11] = [
        Self::Vi,
        Self::En,
        Self::Zh,
        Self::Ko,
        Self::Ja,
        Self::Th,
        Self::Es,
        Self::Pt,
        Self::De,
        Self::Ru,
        Self::Fr,
    ];

    pub fn pick(self, words: Words) -> &'static str {
        words[self as usize]
    }
    /// What its speakers call it.
    pub fn name(self) -> &'static str {
        self.pick([
            "Tiếng Việt",
            "English",
            "简体中文",
            "한국어",
            "日本語",
            "ไทย",
            "Español",
            "Português",
            "Deutsch",
            "Русский",
            "Français",
        ])
    }
    /// The Windows font made for its script. Left to itself, Windows may mix Chinese and Japanese
    /// shapes of the same character in one line.
    pub fn font(self) -> &'static str {
        self.pick([
            "Segoe UI",
            "Segoe UI",
            "Microsoft YaHei UI",
            "Malgun Gothic",
            "Yu Gothic UI",
            "Leelawadee UI",
            "Segoe UI",
            "Segoe UI",
            "Segoe UI",
            "Segoe UI",
            "Segoe UI",
        ])
    }
}
