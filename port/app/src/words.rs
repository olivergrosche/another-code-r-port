//! Der Port spricht Deutsch, wenn das System deutsch ist, sonst Englisch; das Spiel kann auch Französisch, Spanisch und Italienisch.
//! `AC_LANG=de|en|fr|es|it` legt es fest (auf Android gibt es die App vor).

use std::sync::OnceLock;

pub fn german() -> bool {
    console_language() == 2
}

/// Die Sprache, wie die Konsole sie zählt: 1 Englisch, 2 Deutsch, 3 Französisch, 4 Spanisch, 5 Italienisch.
pub fn console_language() -> u8 {
    static LANGUAGE: OnceLock<u8> = OnceLock::new();
    *LANGUAGE.get_or_init(|| std::env::var("AC_LANG").map_or_else(|_| system(), |set| counted(&set)))
}

fn counted(name: &str) -> u8 {
    match name.get(..2) {
        Some("de") => 2,
        Some("fr") => 3,
        Some("es") => 4,
        Some("it") => 5,
        _ => 1,
    }
}

pub fn t<'a>(german_text: &'a str, english: &'a str) -> &'a str {
    if german() { german_text } else { english }
}

#[cfg(windows)]
fn system() -> u8 {
    // SAFETY: nimmt nichts entgegen.
    let language = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() };
    match language & 0x3ff {
        0x07 => 2,
        0x0C => 3,
        0x0A => 4,
        0x10 => 5,
        _ => 1,
    }
}

#[cfg(not(windows))]
fn system() -> u8 {
    ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|name| std::env::var(name).ok().filter(|v| !v.is_empty())).map_or(1, |v| counted(&v))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_language_the_game_lacks_is_english() {
        assert_eq!(["de_DE.UTF-8", "fr", "es-MX", "it", "en-GB", "pl", "", "é"].map(super::counted), [2, 3, 4, 5, 1, 1, 1, 1]);
    }
}
