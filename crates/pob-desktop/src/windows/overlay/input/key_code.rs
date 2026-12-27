//! The number of a key of the overlay in the system.

use pob_session::settings::overlay::OverlayKey;

/// The keys that have a name: the name, the number on macOS, and the number on Windows.
const NAMED: [(&str, u32, u32); 15] = [
    ("Space", 0x31, 0x20),
    ("Tab", 0x30, 0x09),
    ("Backspace", 0x33, 0x08),
    ("Enter", 0x24, 0x0D),
    ("Esc", 0x35, 0x1B),
    ("Home", 0x73, 0x24),
    ("End", 0x77, 0x23),
    ("PageUp", 0x74, 0x21),
    ("PageDown", 0x79, 0x22),
    ("Insert", 0x72, 0x2D),
    ("Delete", 0x75, 0x2E),
    ("Up", 0x7E, 0x26),
    ("Down", 0x7D, 0x28),
    ("Left", 0x7B, 0x25),
    ("Right", 0x7C, 0x27),
];

/// The characters of a US keyboard in the order of their numbers on macOS. A `\0` is another key.
#[cfg(target_os = "macos")]
const CHARACTERS: &str = "ASDFHGZXCV\0BQWERYT123465=97-80]OU[IP\0LJ'K;\\,/NM.\0\0`";

/// The numbers of `F1` to `F20` on macOS, which has no `F21` to `F24`.
#[cfg(target_os = "macos")]
const FUNCTIONS: [u32; 20] = [
    0x7A, 0x78, 0x63, 0x76, 0x60, 0x61, 0x62, 0x64, 0x65, 0x6D, 0x67, 0x6F, 0x69, 0x6B, 0x71, 0x6A,
    0x40, 0x4F, 0x50, 0x5A,
];

/// The numbers of the punctuation keys on Windows. A letter and a digit have their ASCII code.
#[cfg(target_os = "windows")]
const PUNCTUATION: [(char, u32); 11] = [
    ('`', 0xC0),
    ('-', 0xBD),
    ('=', 0xBB),
    ('[', 0xDB),
    (']', 0xDD),
    ('\\', 0xDC),
    (';', 0xBA),
    ('\'', 0xDE),
    (',', 0xBC),
    ('.', 0xBE),
    ('/', 0xBF),
];

/// The number of `key` without its modifiers. `None` for a key that the system does not have.
pub(super) fn key_code(key: OverlayKey) -> Option<u32> {
    let text = key.to_string();
    let name = text.rsplit('+').next()?;
    if let Some((_, macos, windows)) = NAMED.iter().find(|(known, ..)| *known == name) {
        return Some(if cfg!(target_os = "macos") {
            *macos
        } else {
            *windows
        });
    }
    let mut characters = name.chars();
    match (characters.next()?, characters.as_str()) {
        (character, "") => character_code(character),
        ('F', number) => function_code(number.parse().ok()?),
        _ => None,
    }
}

#[cfg(target_os = "macos")]
fn character_code(character: char) -> Option<u32> {
    let place = CHARACTERS.chars().position(|known| known == character)?;
    u32::try_from(place).ok()
}

#[cfg(target_os = "windows")]
fn character_code(character: char) -> Option<u32> {
    if character.is_ascii_alphanumeric() {
        return Some(character.into());
    }
    let found = PUNCTUATION.iter().find(|(known, _)| *known == character);
    found.map(|(_, code)| *code)
}

#[cfg(target_os = "macos")]
fn function_code(number: usize) -> Option<u32> {
    FUNCTIONS.get(number.checked_sub(1)?).copied()
}

#[cfg(target_os = "windows")]
const fn function_code(number: u32) -> Option<u32> {
    if number <= 24 {
        Some(0x6F + number)
    } else {
        None
    }
}
