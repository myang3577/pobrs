//! GPUI interaction tests of the Gear page: the slots, the items of the build, the shared items,
//! the selected item with the items that can replace it, the editor, and the shortcuts of the page.

mod crafting;
mod dialogs;
mod editor;
mod equipment;
mod hover;
mod menus;
mod pool;
mod shared;
mod shortcuts;
mod trade;
mod upgrades;

use std::sync::Arc;

use gpui::{
    Bounds, Entity, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, TestAppContext,
    VisualTestContext,
};
use pob_build::ImportTarget;
use pob_core::Game;
use pob_desktop::tabs::items::ItemsTab;
use pob_desktop::{DesktopApp, SessionController, TabId};
use pob_fixtures::{DesktopFixture, complete_game_data, desktop_tree};
use pob_session::BuildView;
use serde_json::{Value, json};

use crate::support::menu::choose;

pub(crate) use crate::support::app::{new_fixture, open_shell, write_both_games};

/// A build with 2 rings, a flask, and an unused ring.
pub(crate) const ITEMS_XML: &str = r#"<PathOfBuilding>
  <Build targetVersion="3_0" level="50" className="Marauder" mainSocketGroup="1"/>
  <Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes="1,2"/></Tree>
  <Items activeItemSet="1">
    <Item id="1">Rarity: RARE
Doom Bite
Steel Ring
+10 to Strength</Item>
    <Item id="2">Rarity: MAGIC
Divine Life Flask of Staunching</Item>
    <Item id="3">Rarity: RARE
Gale Coil
Iron Ring
+20 to Dexterity</Item>
    <ItemSet id="1">
      <Slot name="Ring 1" itemId="1"/>
      <Slot name="Flask 1" itemId="2" active="false"/>
    </ItemSet>
  </Items>
</PathOfBuilding>"#;

/// An open shell on the Gear page with [`ITEMS_XML`].
pub(crate) struct ItemsShell<'a> {
    pub(crate) app: Entity<DesktopApp>,
    pub(crate) session: Entity<SessionController>,
    pub(crate) cx: &'a mut VisualTestContext,
    _fixture: DesktopFixture,
}

/// Opens the shell with game data, imports `xml`, and shows the Gear page.
pub(crate) fn open_items<'a>(
    label: &str,
    xml: &str,
    cx: &'a mut TestAppContext,
) -> Option<ItemsShell<'a>> {
    open_items_with(label, xml, write_both_games, cx)
}

/// Opens the shell with the game data that `data` writes, imports `xml`, and shows the Gear page.
pub(crate) fn open_items_with<'a>(
    label: &str,
    xml: &str,
    data: impl FnOnce(&DesktopFixture) -> std::path::PathBuf,
    cx: &'a mut TestAppContext,
) -> Option<ItemsShell<'a>> {
    let fixture = new_fixture(label)?;
    let data_dir = data(&fixture);
    let opened = open_shell(&fixture, data_dir, cx);
    Some(show_items(fixture, xml, opened))
}

/// [`open_items_with`] with `trade` as the trade site.
pub(crate) fn open_items_on<'a>(
    label: &str,
    xml: &str,
    data: impl FnOnce(&DesktopFixture) -> std::path::PathBuf,
    trade: Arc<dyn pob_trade::TradeTransport>,
    cx: &'a mut TestAppContext,
) -> Option<ItemsShell<'a>> {
    let fixture = new_fixture(label)?;
    let data_dir = data(&fixture);
    let sites = pob_desktop::windows::Sites {
        trade,
        ..crate::support::app::offline()
    };
    let opened = crate::support::app::open_shell_with(&fixture, data_dir, sites, cx);
    Some(show_items(fixture, xml, opened))
}

/// Imports `xml` in the opened shell and shows the Gear page.
fn show_items<'a>(
    fixture: DesktopFixture,
    xml: &str,
    (app, session, visual): (
        Entity<DesktopApp>,
        Entity<SessionController>,
        &'a mut VisualTestContext,
    ),
) -> ItemsShell<'a> {
    let input = xml.to_owned();
    session.update(visual, |session, cx| {
        session.import_build(input, ImportTarget::New, None, cx);
    });
    visual.run_until_parked();
    app.update(visual, |app, cx| app.select_tab(TabId::Items, cx));
    visual.run_until_parked();
    assert_eq!(
        app.read_with(visual, |app, _| app.active_tab()),
        Some(TabId::Items)
    );
    ItemsShell {
        app,
        session,
        cx: visual,
        _fixture: fixture,
    }
}

impl ItemsShell<'_> {
    /// The current build.
    pub(crate) fn build(&mut self) -> Option<BuildView> {
        self.session
            .read_with(self.cx, |session, _| session.build().cloned())
    }

    /// The Gear page.
    pub(crate) fn tab(&mut self) -> Entity<ItemsTab> {
        self.app
            .read_with(self.cx, |app, _| app.items_tab().clone())
    }

    /// The painted bounds of the element with `selector`.
    pub(crate) fn bounds(&mut self, selector: &str) -> Bounds<Pixels> {
        self.cx.run_until_parked();
        let selector: &'static str = Box::leak(selector.to_owned().into_boxed_str());
        let bounds = self.cx.debug_bounds(selector);
        assert!(bounds.is_some(), "{selector} is painted");
        bounds.unwrap_or_default()
    }

    /// Clicks the element with `selector` with `modifiers`.
    pub(crate) fn click_with(&mut self, selector: &str, modifiers: Modifiers) {
        let center = self.bounds(selector).center();
        self.cx.simulate_click(center, modifiers);
        self.cx.run_until_parked();
    }

    /// Clicks the element with `selector`.
    pub(crate) fn click(&mut self, selector: &str) {
        self.click_with(selector, Modifiers::default());
    }

    /// Presses and releases `button` at the center of the element with `selector`, without
    /// modifiers.
    fn press_and_release(&mut self, selector: &str, button: MouseButton) {
        let position = self.bounds(selector).center();
        self.cx.simulate_event(MouseDownEvent {
            button,
            position,
            modifiers: Modifiers::default(),
            click_count: 1,
            first_mouse: false,
        });
        self.cx.simulate_event(MouseUpEvent {
            button,
            position,
            modifiers: Modifiers::default(),
            click_count: 1,
        });
        self.cx.run_until_parked();
    }

    /// Right-clicks the element with `selector`.
    pub(crate) fn right_click(&mut self, selector: &str) {
        self.press_and_release(selector, MouseButton::Right);
    }

    /// Ctrl+clicks the element with `selector` as macOS delivers it: the Ctrl key goes down, and
    /// the press and release come as the Right button without Ctrl.
    pub(crate) fn macos_ctrl_click(&mut self, selector: &str) {
        self.cx.simulate_modifiers_change(Modifiers::control());
        self.press_and_release(selector, MouseButton::Right);
        self.cx.simulate_modifiers_change(Modifiers::default());
    }

    /// Double-clicks the element with `selector`.
    pub(crate) fn double_click(&mut self, selector: &str) {
        let position = self.bounds(selector).center();
        for click_count in [1, 2] {
            self.cx.simulate_event(MouseDownEvent {
                button: MouseButton::Left,
                position,
                modifiers: Modifiers::default(),
                click_count,
                first_mouse: false,
            });
            self.cx.simulate_event(MouseUpEvent {
                button: MouseButton::Left,
                position,
                modifiers: Modifiers::default(),
                click_count,
            });
        }
        self.cx.run_until_parked();
    }

    /// Drags the element with `from` onto the element with `to`.
    pub(crate) fn drag(&mut self, from: &str, to: &str) {
        let (from, to) = (self.bounds(from).center(), self.bounds(to).center());
        let (left, none) = (MouseButton::Left, Modifiers::default());
        self.cx.simulate_mouse_down(from, left, none);
        let start = gpui::point(from.x + gpui::px(20.), from.y);
        self.cx.simulate_mouse_move(start, left, none);
        self.cx.simulate_mouse_move(to, left, none);
        self.cx.simulate_mouse_up(to, left, none);
        self.cx.run_until_parked();
    }

    /// Moves the pointer over the element with `selector`.
    pub(crate) fn hover(&mut self, selector: &str) {
        let center = self.bounds(selector).center();
        self.cx
            .simulate_mouse_move(center, None, Modifiers::default());
        self.cx.run_until_parked();
    }

    /// Types `keys` and lets the edits run.
    pub(crate) fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    /// The item ID in `slot` of the active item set.
    pub(crate) fn item_in(&mut self, slot: &str) -> Option<u32> {
        self.build()?
            .items
            .iter()
            .find(|item| item.slot == slot)
            .map(|item| item.id)
    }
}

/// Writes `PoE` 1 game data with the `bases` and `item_affixes` of `tables`, the desktop test tree,
/// and `PoE` 2 game data, and returns the data directory.
pub(crate) fn write_poe1_data(fixture: &DesktopFixture, tables: Value) -> std::path::PathBuf {
    let dir = fixture.root().join("data");
    let mut raw = json!({
        "game": "poe1", "upstream_commit": "test", "gems": [], "skills": [],
        "timeless_index": {"size": 0, "size_notable": 0, "local_to_global": [],
            "nodes": [{"id": 1, "index": 0, "size": 0}]}
    });
    if let (Some(raw), Value::Object(tables)) = (raw.as_object_mut(), tables) {
        raw.extend(tables);
    }
    let data = complete_game_data(raw);
    let (tree, data) = (desktop_tree(Game::Poe1), serde_json::from_value(data));
    assert!(tree.is_ok(), "the test tree loads");
    assert!(
        data.is_ok(),
        "the test game data parses: {:?}",
        data.as_ref().err()
    );
    let (Ok(tree), Ok(data)) = (tree, data) else {
        return write_both_games(fixture);
    };
    assert!(
        fixture
            .write_game_data_with_tree("data", &tree, &data)
            .is_ok()
    );
    assert!(fixture.write_game_data(Game::Poe2, "data").is_ok());
    dir
}

impl ItemsShell<'_> {
    /// The text of the display item, or empty without one.
    pub(crate) fn display_raw(&mut self) -> String {
        self.build()
            .and_then(|build| build.display_item)
            .map_or_default(|item| item.raw)
    }

    /// Chooses the entry `label` of the "..." menu of the gear.
    pub(crate) fn choose_gear(&mut self, label: &str) {
        let tab = self.tab();
        let menu = tab.update(self.cx, |tab, cx| tab.gear_menu(cx));
        assert!(choose(&menu, label, self.cx), "the menu has {label}");
        self.cx.run_until_parked();
    }

    /// Lists every item of the build, in the order of their names.
    pub(crate) fn list_build_items(&mut self) {
        self.choose_gear("Show all items");
        self.click("upgrade-filters");
        self.pick("upgrade-sort", "name");
        self.click("upgrade-filters");
    }

    /// Chooses the entry `label` of "Add an item".
    pub(crate) fn add_item(&mut self, label: &str) {
        let tab = self.tab();
        let menu = tab.update(self.cx, |_, cx| ItemsTab::add_menu(cx));
        assert!(choose(&menu, label, self.cx), "the menu has {label}");
        self.cx.run_until_parked();
    }

    /// Picks the entry of drop-down `selector` that starts with `typed`.
    pub(crate) fn pick(&mut self, selector: &str, typed: &str) {
        self.click(selector);
        let keys: Vec<String> = typed.chars().map(|c| c.to_string()).collect();
        self.keys(&format!("{} enter", keys.join(" ")));
    }
}
