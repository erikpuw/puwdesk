#[derive(Debug, PartialEq, Eq)]
pub enum TrayEvent {
    Settings,
    Menu,
}
pub fn decode(notification: isize) -> Option<TrayEvent> {
    match notification as u32 & 0xffff {
        0x0202 | 0x0203 | 0x0400 | 0x0401 => Some(TrayEvent::Settings),
        0x0205 | 0x007b => Some(TrayEvent::Menu),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decodes_legacy_and_v4_context_menu_and_selection() {
        for notification in [0x0205, 0x007b, 0x0001_007b, 0x0001_0205] {
            assert_eq!(decode(notification), Some(TrayEvent::Menu));
        }
        for notification in [0x0202, 0x0203, 0x0001_0400, 0x0001_0401] {
            assert_eq!(decode(notification), Some(TrayEvent::Settings));
        }
        assert_eq!(decode(0x0001_0200), None);
    }
}
