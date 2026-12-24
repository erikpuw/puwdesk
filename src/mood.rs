//! What a user may choose for a theme's time, weather and sound.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TimeOfDay {
    /// Follow the Windows clock.
    #[default]
    Clock,
    Morning,
    Noon,
    Afternoon,
    Evening,
    Night,
}
impl TimeOfDay {
    pub const ALL: [Self; 6] = [
        Self::Clock,
        Self::Morning,
        Self::Noon,
        Self::Afternoon,
        Self::Evening,
        Self::Night,
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sky {
    /// Change by itself.
    #[default]
    Auto,
    Clear,
    Windy,
    Rain,
    Storm,
}
impl Sky {
    pub const ALL: [Self; 5] = [
        Self::Auto,
        Self::Clear,
        Self::Windy,
        Self::Rain,
        Self::Storm,
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Mood {
    pub time: TimeOfDay,
    pub sky: Sky,
    pub music: bool,
    pub sound: bool,
}
