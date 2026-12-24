//! Indonesian if Windows is shown in Indonesian, otherwise English.
use std::sync::OnceLock;
use windows::{core::HSTRING, Win32::Globalization::GetUserDefaultUILanguage};

/// The low 10 bits are the language, the others the region.
fn is_indonesian(id: u16) -> bool { id & 0x3FF == 0x21 }

/// Picks the text to show.
pub fn t(english: &'static str, indonesian: &'static str) -> &'static str {
    static INDONESIAN: OnceLock<bool> = OnceLock::new();
    if *INDONESIAN.get_or_init(|| is_indonesian(unsafe { GetUserDefaultUILanguage() })) { indonesian } else { english }
}

/// The same, for Windows.
pub fn tw(english: &'static str, indonesian: &'static str) -> HSTRING { t(english, indonesian).into() }

#[cfg(test)]
mod tests {
    use super::is_indonesian;

    #[test]
    fn knows_indonesian() {
        assert!(is_indonesian(0x0421));
        assert!(!is_indonesian(0x0409)); // English
        assert!(!is_indonesian(0x043E)); // Malay
    }
}
