//! The icons of the facts of an item: the orb that makes the state, or the symbol that the game
//! shows on the item.

use pob_core::Game;

use crate::Sessions;
use crate::views::items::clipboard::game_item::GameItemState;

/// The icon of a fact of an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FactIcon {
    /// The currency with this name.
    Currency(&'static str),
    /// The currency with this name, which nobody used on the item. It shows without colors.
    Unused(&'static str),
    /// The symbol with this key in the interface of the game.
    Symbol(&'static str),
}

/// The orb that corrupts an item.
pub(super) const VAAL_ORB: &str = "Vaal Orb";

impl FactIcon {
    /// The icon of `state` in `game`. `None` when no orb or symbol stands for it.
    pub(super) const fn of_state(game: Game, state: GameItemState) -> Option<Self> {
        Some(match (state, game) {
            (GameItemState::Corrupted | GameItemState::TwiceCorrupted, _) => {
                Self::Currency(VAAL_ORB)
            }
            (GameItemState::Mirrored, _) => Self::Currency("Mirror of Kalandra"),
            (GameItemState::Sanctified, _) => Self::Currency("Omen of Sanctification"),
            (GameItemState::Fractured, Game::Poe1) => Self::Symbol("fracturedicon"),
            (GameItemState::Fractured, Game::Poe2) => Self::Symbol("fractureditemsymbol"),
            (GameItemState::Synthesised, _) => Self::Symbol("synthesisicon"),
            (GameItemState::Shaper, _) => Self::Symbol("shapericon"),
            (GameItemState::Elder, _) => Self::Symbol("eldericon"),
            (GameItemState::Crusader, _) => Self::Symbol("crusadericon"),
            (GameItemState::Hunter, _) => Self::Symbol("huntericon"),
            (GameItemState::Redeemer, _) => Self::Symbol("redeemericon"),
            (GameItemState::Warlord, _) => Self::Symbol("warlordicon"),
            _ => return None,
        })
    }
}

impl Sessions {
    /// The path of the art of `icon` (under `assets/<game>/`). `None` when `game` has no such art.
    #[must_use]
    pub fn fact_icon_art(&self, game: Game, icon: FactIcon) -> Option<String> {
        match icon {
            FactIcon::Currency(name) | FactIcon::Unused(name) => self.currency_name_art(game, name),
            FactIcon::Symbol(key) => {
                let manifest = self.assets().game_asset_manifest(game).ok().flatten()?;
                manifest.ui_icons.get(key).cloned()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use pob_core::Game;
    use pob_fixtures::{DesktopFixture, workspace_data_dir};

    use super::{FactIcon, GameItemState};
    use crate::Sessions;
    use crate::assets::AssetStore;

    const STATES: [(Game, &[GameItemState]); 2] = [
        (
            Game::Poe1,
            &[
                GameItemState::Corrupted,
                GameItemState::Mirrored,
                GameItemState::Fractured,
                GameItemState::Synthesised,
                GameItemState::Shaper,
                GameItemState::Elder,
                GameItemState::Crusader,
                GameItemState::Hunter,
                GameItemState::Redeemer,
                GameItemState::Warlord,
            ],
        ),
        (
            Game::Poe2,
            &[
                GameItemState::Corrupted,
                GameItemState::TwiceCorrupted,
                GameItemState::Mirrored,
                GameItemState::Fractured,
                GameItemState::Sanctified,
            ],
        ),
    ];
    const QUALITY: [&str; 4] = [
        "Gemcutter's Prism",
        "Blacksmith's Whetstone",
        "Armourer's Scrap",
        "Glassblower's Bauble",
    ];
    const OTHERS: [(Game, &[&str]); 2] = [
        (Game::Poe1, &["Orb of Fusing"]),
        (
            Game::Poe2,
            &[
                "Artificer's Orb",
                "Lesser Jeweller's Orb",
                "Arcanist's Etcher",
            ],
        ),
    ];

    #[test]
    fn each_icon_has_art_in_its_game() -> Result<(), Box<dyn std::error::Error>> {
        let folder = DesktopFixture::new("fact_icons")?;
        let data = workspace_data_dir();
        let assets = AssetStore::default();
        assets.set_data_dir(Game::Poe1, &data);
        assets.set_data_dir(Game::Poe2, &data);
        let sessions = Sessions::new(folder.root(), assets);
        let has_art = |game: Game, icon: FactIcon| {
            let path = sessions.fact_icon_art(game, icon);
            let path = path.unwrap_or_else(|| unreachable!("{game} {icon:?} has no art"));
            let file = data.join("assets").join(game.to_string()).join(&path);
            assert!(file.is_file(), "{}", file.display());
        };
        for (game, states) in STATES {
            for state in states {
                let icon = FactIcon::of_state(game, *state);
                has_art(game, icon.ok_or_else(|| format!("{game} {state:?}"))?);
            }
        }
        for (game, names) in OTHERS {
            for name in names.iter().chain(&QUALITY) {
                has_art(game, FactIcon::Currency(name));
            }
        }
        Ok(())
    }
}
