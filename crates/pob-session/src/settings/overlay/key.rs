//! A key of the in-game overlay, such as `Ctrl+D`.

use std::fmt;
use std::str::FromStr;

use serde::Serialize;

/// The keys that have a name and not a character: the name that the user reads, and the name that
/// the window system gives.
const NAMED_KEYS: [(&str, &str); 15] = [
    ("Space", "space"),
    ("Tab", "tab"),
    ("Backspace", "backspace"),
    ("Enter", "enter"),
    ("Esc", "escape"),
    ("Home", "home"),
    ("End", "end"),
    ("PageUp", "pageup"),
    ("PageDown", "pagedown"),
    ("Insert", "insert"),
    ("Delete", "delete"),
    ("Up", "up"),
    ("Down", "down"),
    ("Left", "left"),
    ("Right", "right"),
];

/// The punctuation keys of a US keyboard.
const PUNCTUATION: &str = "`-=[]\\;',./";

/// The characters that a US keyboard types with Shift, and the key of each. The window system gives
/// the character and does not say that the user holds Shift.
const SHIFTED: [(char, char); 21] = [
    ('~', '`'),
    ('!', '1'),
    ('@', '2'),
    ('#', '3'),
    ('$', '4'),
    ('%', '5'),
    ('^', '6'),
    ('&', '7'),
    ('*', '8'),
    ('(', '9'),
    (')', '0'),
    ('_', '-'),
    ('+', '='),
    ('{', '['),
    ('}', ']'),
    ('|', '\\'),
    (':', ';'),
    ('"', '\''),
    ('<', ','),
    ('>', '.'),
    ('?', '/'),
];

/// The number of the last function key.
const LAST_FUNCTION_KEY: u8 = 24;

/// The keys that the game needs: for its chat, to copy an item, and to change the stash tab.
const GAME_KEYS: [&str; 16] = [
    "Enter",
    "Esc",
    "Home",
    "Delete",
    "Backspace",
    "Up",
    "Down",
    "Left",
    "Right",
    "Ctrl+C",
    "Ctrl+V",
    "Ctrl+A",
    "Ctrl+F",
    "Ctrl+Enter",
    "Ctrl+Left",
    "Ctrl+Right",
];

/// Why the overlay cannot use a key.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum OverlayKeyError {
    /// The keyboard has the key, but the overlay does not know it, or it has a modifier other than
    /// Ctrl, Alt, and Shift.
    #[error("pobrs can't use {0}. Pick another key.")]
    Unknown(String),
    /// The game needs the key.
    #[error("{0} is used by the game. Pick another key.")]
    UsedByGame(String),
    /// The key types text, so the user could not type it in the chat of the game.
    #[error("Add Ctrl or Alt, so you can still type {0} in chat.")]
    TypesText(String),
}

/// The modifiers that the user holds with a key.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyModifiers {
    /// The Ctrl key, also on macOS.
    pub ctrl: bool,
    /// The Alt key, which is Option on macOS.
    pub alt: bool,
    /// The Shift key.
    pub shift: bool,
}

/// The key that the user presses with the modifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum BaseKey {
    /// An uppercase letter, a digit, or punctuation.
    Character(char),
    /// `F1` to `F24`.
    Function(u8),
    /// The name of [`NAMED_KEYS`] that the user reads.
    Named(&'static str),
}

impl BaseKey {
    /// Reads the name that the user reads or that the window system gives.
    fn parse(name: &str) -> Option<Self> {
        let mut characters = name.chars();
        if let (Some(character), None) = (characters.next(), characters.next()) {
            let known = character.is_ascii_alphanumeric() || PUNCTUATION.contains(character);
            return known.then_some(Self::Character(character.to_ascii_uppercase()));
        }
        if let Some((label, _)) = NAMED_KEYS
            .iter()
            .find(|(label, system)| name == *label || name == *system)
        {
            return Some(Self::Named(label));
        }
        let number = name.strip_prefix(['F', 'f'])?;
        let number: u8 = number.parse().ok()?;
        (1..=LAST_FUNCTION_KEY)
            .contains(&number)
            .then_some(Self::Function(number))
    }
}

impl fmt::Display for BaseKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Character(character) => write!(f, "{character}"),
            Self::Function(number) => write!(f, "F{number}"),
            Self::Named(name) => f.write_str(name),
        }
    }
}

/// A key with its modifiers that the overlay can use in the game. It is never a key that the game
/// needs or that types text in its chat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(into = "String")]
pub struct OverlayKey {
    modifiers: KeyModifiers,
    base: BaseKey,
}

impl OverlayKey {
    /// The `Esc` key, which closes a window of the overlay. The user cannot pick it, because the
    /// game needs it.
    pub const ESC: Self = Self {
        modifiers: KeyModifiers {
            ctrl: false,
            alt: false,
            shift: false,
        },
        base: BaseKey::Named("Esc"),
    };

    /// The key `name` with `modifiers`. `name` is the name that the user reads or that the window
    /// system gives, such as `D` or `d`, `F5` or `f5`, `Space` or `space`, and `!` for `Shift+1`.
    ///
    /// # Errors
    ///
    /// Returns an error if the overlay does not know the key, or if the game needs it.
    pub fn new(mut modifiers: KeyModifiers, name: &str) -> Result<Self, OverlayKeyError> {
        let shifted = SHIFTED
            .iter()
            .find(|(typed, _)| name.chars().eq([*typed]))
            .map(|(_, key)| BaseKey::Character(*key));
        modifiers.shift |= shifted.is_some();
        let base = shifted
            .or_else(|| BaseKey::parse(name))
            .ok_or_else(|| OverlayKeyError::Unknown(name.to_owned()))?;
        let key = Self { modifiers, base };
        let label = key.to_string();
        if GAME_KEYS.contains(&label.as_str()) {
            return Err(OverlayKeyError::UsedByGame(label));
        }
        if key.types_text() {
            return Err(OverlayKeyError::TypesText(label));
        }
        Ok(key)
    }

    /// The modifiers of the key.
    #[must_use]
    pub const fn modifiers(self) -> KeyModifiers {
        self.modifiers
    }

    /// Whether the key types text in the chat. `Shift+Space` is the exception: Awakened `PoE` Trade
    /// uses it too, and a space with no modifier types the same.
    fn types_text(self) -> bool {
        let KeyModifiers { ctrl, alt, shift } = self.modifiers;
        if ctrl || alt {
            return false;
        }
        match self.base {
            BaseKey::Character(_) => true,
            BaseKey::Function(_) => false,
            BaseKey::Named(name) => name == "Space" && !shift,
        }
    }
}

const NO_MODIFIERS: KeyModifiers = KeyModifiers {
    ctrl: false,
    alt: false,
    shift: false,
};

/// The default key of the price check.
pub(super) const CTRL_D: OverlayKey = OverlayKey {
    modifiers: KeyModifiers {
        ctrl: true,
        ..NO_MODIFIERS
    },
    base: BaseKey::Character('D'),
};

/// The default key of the wiki.
pub(super) const CTRL_ALT_W: OverlayKey = OverlayKey {
    modifiers: KeyModifiers {
        ctrl: true,
        alt: true,
        ..NO_MODIFIERS
    },
    base: BaseKey::Character('W'),
};

/// The default key of the Database.
pub(super) const CTRL_ALT_D: OverlayKey = OverlayKey {
    modifiers: KeyModifiers {
        ctrl: true,
        alt: true,
        ..NO_MODIFIERS
    },
    base: BaseKey::Character('D'),
};

/// The default key of the app over the game.
pub(super) const SHIFT_SPACE: OverlayKey = OverlayKey {
    modifiers: KeyModifiers {
        shift: true,
        ..NO_MODIFIERS
    },
    base: BaseKey::Named("Space"),
};

/// The function key `number` with no modifier, for the default chat keys.
pub(super) const fn function_key(number: u8) -> OverlayKey {
    OverlayKey {
        modifiers: NO_MODIFIERS,
        base: BaseKey::Function(number),
    }
}

impl fmt::Display for OverlayKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let KeyModifiers { ctrl, alt, shift } = self.modifiers;
        for (held, name) in [(ctrl, "Ctrl"), (alt, "Alt"), (shift, "Shift")] {
            if held {
                write!(f, "{name}+")?;
            }
        }
        write!(f, "{}", self.base)
    }
}

impl FromStr for OverlayKey {
    type Err = OverlayKeyError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let mut modifiers = KeyModifiers::default();
        let mut parts: Vec<&str> = text.split('+').collect();
        let name = parts.pop().unwrap_or_default();
        for part in parts {
            match part {
                "Ctrl" => modifiers.ctrl = true,
                "Alt" => modifiers.alt = true,
                "Shift" => modifiers.shift = true,
                _ => return Err(OverlayKeyError::Unknown(text.to_owned())),
            }
        }
        Self::new(modifiers, name).map_err(|error| match error {
            OverlayKeyError::Unknown(_) => OverlayKeyError::Unknown(text.to_owned()),
            error => error,
        })
    }
}

impl From<OverlayKey> for String {
    fn from(key: OverlayKey) -> Self {
        key.to_string()
    }
}
