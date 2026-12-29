//! Language numbers are part of native.v1.json. Zero follows the OS.
//! Only UI keys pass through this module. File names, user text and persisted
//! keys (including imported names) never go through a display translation.
use std::sync::atomic::{AtomicU8, Ordering};

include!(concat!(env!("OUT_DIR"), "/labels.rs"));
pub const NAMES: [&str; 6] = [
    "システム",
    "日本語",
    "English",
    "简体中文",
    "繁體中文",
    "한국어",
];
static LANGUAGE: AtomicU8 = AtomicU8::new(1);

pub fn select(choice: u8) {
    let value = match choice {
        1..=5 => choice,
        _ => system(),
    };
    LANGUAGE.store(value, Ordering::Relaxed);
}

pub fn current() -> u8 {
    LANGUAGE.load(Ordering::Relaxed)
}

pub fn t(key: &'static str) -> &'static str {
    localized(key, current())
}

pub fn localized(key: &'static str, id: u8) -> &'static str {
    if (2..=5).contains(&id) {
        if let Ok(i) = MESSAGES.binary_search_by_key(&key, |(s, _)| *s) {
            return MESSAGES[i].1[id as usize - 2];
        }
    }
    key
}

#[cfg(any(windows, test))]
fn windows_language(lang: u16) -> u8 {
    match lang & 0x03ff {
        0x11 => 1,
        0x04 if matches!(lang >> 10, 1 | 3 | 5 | 31) => 4, // Taiwan, HK, Macao, zh-Hant
        0x04 => 3,
        0x12 => 5,
        _ => 2,
    }
}

#[cfg(windows)]
fn system() -> u8 {
    // SAFETY: Returns the UI language ID for the current user, no pointers.
    windows_language(unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() })
}

#[cfg(not(windows))]
fn system() -> u8 {
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(|v| std::env::var(v).ok())
        .find(|s| !s.is_empty())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let parts: Vec<_> = locale.split(['_', '-', '.', '@']).collect();
    match parts[0] {
        "ja" => 1,
        "ko" => 5,
        "zh" if parts
            .iter()
            .any(|s| matches!(*s, "tw" | "hk" | "mo" | "hant")) =>
        {
            4
        }
        "zh" => 3,
        _ => 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_language_follows_script_and_region() {
        for (id, want) in [
            (0x411, 1),
            (0x409, 2),
            (0x804, 3),
            (0x1004, 3),
            (0x404, 4),
            (0xc04, 4),
            (0x1404, 4),
            (0x7c04, 4),
            (0x412, 5),
            (0x40c, 2),
        ] {
            assert_eq!(windows_language(id), want);
        }
    }

    #[test]
    fn all_five_languages_are_embedded() {
        for (id, expected) in (1..=5).zip(["設定", "Settings", "设置", "設定", "설정"]) {
            assert_eq!(localized("設定", id), expected);
        }
        for (key, row) in MESSAGES {
            for (id, value) in (2..=5).zip(row) {
                assert_eq!(localized(key, id), *value);
            }
        }
    }
}
