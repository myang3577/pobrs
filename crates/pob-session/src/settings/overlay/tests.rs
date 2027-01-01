//! Tests for the overlay settings, their defaults, and their keys.

use pob_core::Game;
use pob_fixtures::DesktopFixture;
use serde_json::json;

use super::{
    ChatGames, ChatKey, ChatText, KeyModifiers, OverlayAction, OverlayKey, OverlayKeyError,
    OverlaySettings,
};
use crate::Sessions;
use crate::assets::AssetStore;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn chat(key: &str, text: &str, games: ChatGames) -> Result<ChatKey, Box<dyn std::error::Error>> {
    Ok(ChatKey {
        key: key.parse()?,
        text: ChatText::new(text)?,
        games,
    })
}

#[test]
fn everyone_starts_with_the_same_keys() -> TestResult {
    let settings = OverlaySettings::default();
    assert!(!settings.enabled());
    assert_eq!(settings.league(Game::Poe1), None);
    let keys = OverlayAction::ALL.map(|action| settings.key(action).to_string());
    assert_eq!(keys, ["Shift+Space", "Ctrl+D", "Ctrl+Alt+D", "Ctrl+Alt+W"]);
    assert_eq!(
        settings.chat_keys(),
        [
            chat("F4", "/monastery", ChatGames::Poe1)?,
            chat("F5", "/hideout", ChatGames::Both)?,
            chat("F7", "/global 1", ChatGames::Both)?,
            chat("F8", "/global 820", ChatGames::Both)?,
            chat("F9", "/exit", ChatGames::Both)?,
            chat("F10", "/sanctum", ChatGames::Poe1)?,
            chat("F11", "/kingsmarch", ChatGames::Poe1)?,
        ]
    );
    Ok(())
}

#[test]
fn the_default_keys_pass_the_checks_of_the_keys_that_a_user_picks() -> TestResult {
    let mut settings = OverlaySettings::default();
    for action in OverlayAction::ALL {
        let key = settings.key(action);
        assert_eq!(key.to_string().parse(), Ok(key));
        settings.set_key(action, key)?;
    }
    for chat in settings.chat_keys() {
        assert_eq!(chat.key.to_string().parse(), Ok(chat.key));
    }
    settings.set_chat_keys(settings.chat_keys())?;
    assert_eq!(settings, OverlaySettings::default());
    Ok(())
}

#[test]
fn a_key_reads_the_names_of_the_window_system() -> TestResult {
    for (name, label) in [
        ("d", "Ctrl+Alt+Shift+D"),
        ("f12", "Ctrl+Alt+Shift+F12"),
        ("pageup", "Ctrl+Alt+Shift+PageUp"),
        ("!", "Ctrl+Alt+Shift+1"),
        ("_", "Ctrl+Alt+Shift+-"),
        ("+", "Ctrl+Alt+Shift+="),
        (":", "Ctrl+Alt+Shift+;"),
    ] {
        // The window system gives Shift for a letter, but not for a character that needs Shift.
        let held = KeyModifiers {
            ctrl: true,
            alt: true,
            shift: name.chars().all(char::is_alphanumeric),
        };
        let key = OverlayKey::new(held, name)?;
        assert_eq!(key.to_string(), label);
        assert_eq!(label.parse(), Ok(key));
    }
    let typed = OverlayKey::new(KeyModifiers::default(), "&");
    assert_eq!(typed, Err(OverlayKeyError::TypesText("Shift+7".to_owned())));
    Ok(())
}

#[test]
fn the_keys_of_the_game_and_its_chat_are_refused() {
    let error = |text: &str| text.parse::<OverlayKey>().err().map(|err| err.to_string());
    for key in [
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
    ] {
        let message = format!("{key} is used by the game. Pick another key.");
        assert_eq!(error(key), Some(message));
    }
    for key in ["W", "Shift+W", "7", "Shift+7", "/", "Space"] {
        let message = format!("Add Ctrl or Alt, so you can still type {key} in chat.");
        assert_eq!(error(key), Some(message));
    }
    for key in ["Cmd+D", "F0", "F25", "Volume", "é", "Ctrl+", ""] {
        assert_eq!(
            key.parse::<OverlayKey>(),
            Err(OverlayKeyError::Unknown(key.to_owned()))
        );
    }
}

#[test]
fn an_action_does_not_get_a_key_that_is_in_use() -> TestResult {
    let mut settings = OverlaySettings::default();
    let before = settings.clone();
    let mut error = |key: &str, action| -> Result<Option<String>, OverlayKeyError> {
        let result = settings.set_key(action, key.parse()?);
        Ok(result.err().map(|err| err.to_string()))
    };
    assert_eq!(
        error("Ctrl+D", OverlayAction::OpenWiki)?.as_deref(),
        Some("Ctrl+D is the price check key. Pick another key.")
    );
    assert_eq!(
        error("Ctrl+Alt+W", OverlayAction::CheckPrice)?.as_deref(),
        Some("Ctrl+Alt+W opens the wiki. Pick another key.")
    );
    assert_eq!(
        error("Shift+Space", OverlayAction::CheckPrice)?.as_deref(),
        Some("Shift+Space opens pobrs in game. Pick another key.")
    );
    assert_eq!(
        error("Ctrl+Alt+D", OverlayAction::OpenWiki)?.as_deref(),
        Some("Ctrl+Alt+D opens the item in the Database. Pick another key.")
    );
    assert_eq!(
        error("F4", OverlayAction::OpenApp)?.as_deref(),
        Some("F4 already sends /monastery. Pick another key."),
        "the actions work in both games"
    );
    assert_eq!(settings, before);
    Ok(())
}

#[test]
fn a_chat_key_can_send_another_text_in_the_other_game() -> TestResult {
    let mut settings = OverlaySettings::default();
    let poe1 = chat("F2", "/monastery", ChatGames::Poe1)?;
    let poe2 = chat("F2", "/hideout", ChatGames::Poe2)?;
    let both = chat("F2", "/exit", ChatGames::Both)?;
    settings.set_chat_keys(vec![poe1.clone(), poe2.clone()])?;
    assert_eq!(settings.chat_keys(), [poe1.clone(), poe2.clone()]);

    for keys in [
        vec![poe1.clone(), both.clone()],
        vec![both, poe2.clone()],
        vec![poe1.clone(), poe1.clone()],
    ] {
        assert!(settings.set_chat_keys(keys).is_err());
    }
    let on_action = settings.set_chat_keys(vec![chat("Ctrl+D", "/exit", ChatGames::Poe1)?]);
    assert_eq!(
        on_action.err().map(|err| err.to_string()).as_deref(),
        Some("Ctrl+D is the price check key. Pick another key.")
    );
    assert_eq!(settings.chat_keys(), [poe1, poe2]);
    Ok(())
}

#[test]
fn a_chat_key_sends_one_line() -> TestResult {
    assert_eq!(ChatText::new("  /global 1 ")?.as_str(), "/global 1");
    assert_eq!(ChatText::new("a\tb")?.as_str(), "a b");
    for text in ["", " \t ", "/hideout\n/exit", "a\rb", "a\u{2028}b"] {
        assert!(ChatText::new(text).is_err(), "{text:?}");
    }
    Ok(())
}

#[test]
fn the_overlay_settings_stay_for_the_next_launch() -> TestResult {
    let dir = DesktopFixture::new("overlay_settings")?;
    let path = dir.root().join("settings.json");
    std::fs::write(&path, r#"{"build_sort":"level"}"#)?;
    let app = || Sessions::new(dir.root(), AssetStore::default());
    let sessions = app();
    assert_eq!(sessions.overlay(), OverlaySettings::default());

    let mut changed = sessions.overlay();
    changed.set_enabled(true);
    changed.set_league(Game::Poe2, Some("Standard".to_owned()));
    changed.set_key(OverlayAction::OpenWiki, "Ctrl+Shift+W".parse()?)?;
    changed.set_chat_keys(vec![chat("F6", "gg", ChatGames::Poe2)?])?;
    sessions.set_overlay(changed.clone())?;
    assert_eq!(app().overlay(), changed);
    let contents: serde_json::Value = serde_json::from_slice(&std::fs::read(&path)?)?;
    assert_eq!(
        contents["overlay"],
        json!({
            "enabled": true,
            "poe1_league": null,
            "poe2_league": "Standard",
            "check_price_key": null,
            "open_wiki_key": "Ctrl+Shift+W",
            "open_database_key": null,
            "open_settings_key": null,
            "chat_keys": [{ "key": "F6", "text": "gg", "game": "poe2" }]
        })
    );

    changed.reset_keys();
    assert_eq!(
        changed.chat_keys(),
        OverlaySettings::default().chat_keys(),
        "a reset removes the saved keys, so that a new version can change the defaults"
    );
    sessions.set_overlay(changed)?;
    let contents: serde_json::Value = serde_json::from_slice(&std::fs::read(&path)?)?;
    assert_eq!(contents["overlay"]["chat_keys"], json!(null));
    assert_eq!(contents["overlay"]["open_wiki_key"], json!(null));
    Ok(())
}

#[test]
fn a_settings_file_with_unusable_keys_keeps_its_other_settings() -> TestResult {
    let dir = DesktopFixture::new("overlay_unusable_keys")?;
    let saved = json!({
        "zoom_percent": 125,
        "overlay": {
            "enabled": true,
            "poe1_league": "Standard",
            "check_price_key": "Enter",
            "open_wiki_key": "F6",
            "chat_keys": [
                { "key": "F5", "text": "/hideout\n/exit", "game": "both" },
                { "key": "Up", "text": "/hideout", "game": "both" },
                { "key": "F6", "text": "/hideout", "game": "both" },
                { "key": "F7", "text": "/hideout", "game": "both" },
                { "key": "F7", "text": "/exit", "game": "poe2" }
            ]
        }
    });
    std::fs::write(dir.root().join("settings.json"), saved.to_string())?;
    let sessions = Sessions::new(dir.root(), AssetStore::default());
    assert_eq!(sessions.zoom_percent(), 125);
    let mut overlay = sessions.overlay();
    assert!(overlay.enabled());
    assert_eq!(overlay.league(Game::Poe1), Some("Standard"));
    assert_eq!(overlay.key(OverlayAction::CheckPrice).to_string(), "Ctrl+D");
    assert_eq!(overlay.key(OverlayAction::OpenWiki).to_string(), "F6");
    let usable = [chat("F7", "/hideout", ChatGames::Both)?];
    assert_eq!(overlay.chat_keys(), usable);
    overlay.set_chat_keys(usable.to_vec())?;
    Ok(())
}

#[test]
fn two_actions_never_have_one_key() -> TestResult {
    let read = |price: &str, wiki: &str| {
        serde_json::from_value::<OverlaySettings>(
            json!({ "check_price_key": price, "open_wiki_key": wiki }),
        )
        .map(|settings| {
            [OverlayAction::CheckPrice, OverlayAction::OpenWiki]
                .map(|action| settings.key(action).to_string())
        })
    };
    assert_eq!(
        read("Ctrl+Alt+W", "Ctrl+D")?,
        ["Ctrl+Alt+W", "Ctrl+D"],
        "a swap"
    );
    assert_eq!(read("F6", "F6")?, ["Ctrl+D", "F6"]);
    assert_eq!(
        read("F6", "Ctrl+Alt+D")?,
        ["F6", "Ctrl+Alt+W"],
        "the default key of another action"
    );
    assert_eq!(
        read("Ctrl+Alt+W", "Ctrl+Alt+D")?,
        ["Ctrl+D", "Ctrl+Alt+W"],
        "a default key that the other action has"
    );
    Ok(())
}

#[test]
fn a_check_of_a_chat_key_names_the_other_chat_key() -> TestResult {
    let settings = OverlaySettings::default();
    let check = |key: &str, games, except| -> Result<Option<String>, OverlayKeyError> {
        let result = settings.check_chat_key(key.parse()?, games, except);
        Ok(result.err().map(|err| err.to_string()))
    };
    let used = Some("F5 already sends /hideout. Pick another key.");
    assert_eq!(check("F5", ChatGames::Poe1, Some(0))?.as_deref(), used);
    assert_eq!(check("F5", ChatGames::Poe1, None)?.as_deref(), used);
    assert_eq!(check("F5", ChatGames::Both, Some(1))?, None);
    assert_eq!(check("F4", ChatGames::Poe2, None)?, None);
    assert_eq!(
        check("Ctrl+D", ChatGames::Poe2, Some(1))?.as_deref(),
        Some("Ctrl+D is the price check key. Pick another key.")
    );
    Ok(())
}
