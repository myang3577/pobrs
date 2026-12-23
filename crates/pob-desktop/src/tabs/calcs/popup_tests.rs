//! Cell tooltips in a Calcs breakdown.

use std::path::Path;

use gpui::{AppContext, Bounds, Modifiers, TestAppContext, VisualTestContext, point, px, size};
use pob_build::{
    BreakdownCellTooltip, BreakdownCellView, BreakdownColumnView, BreakdownTableView,
    BreakdownView, CellBreakdownPart, CellBreakdownView, TextSpan,
};
use pob_core::Game;
use pob_fixtures::{DesktopFixture, desktop_game_data, desktop_tree, item_base};
use pob_session::{BuildSession, SessionKind, Sessions};
use serde_json::json;

use super::{BreakdownPopup, DismissBreakdown, JumpToPassiveNode};
use crate::session::SessionController;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The `Brute` notable of the fixture tree.
const NODE: u32 = 2;
const ROW: &str = "breakdown-part-0-0-0-0";
const ITEM_CARD: &str = "calcs-breakdown-item-card";

const BRUTE_XML: &str = r#"<PathOfBuilding><Build targetVersion="3_0" level="1" className="Marauder"/>
<Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes="1,2"/></Tree>
<Items activeItemSet="1">
<Item id="1">Rarity: NORMAL
Iron Ring</Item>
<ItemSet id="1"/>
</Items></PathOfBuilding>"#;

const BLOODGRIP_XML: &str = r#"<PathOfBuilding><Build targetVersion="3_0" level="30" className="Marauder"/>
<Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes="1"/></Tree>
<Items activeItemSet="1">
<Item id="1">Rarity: UNIQUE
Bloodgrip
Marble Amulet
Variant: Pre 3.0.0
Variant: Current
Selected Variant: 2
{variant:1}Coral Amulet
{variant:2}Marble Amulet
Implicits: 0
+60 to maximum Life</Item>
<ItemSet id="1"><Slot name="Amulet" itemId="1"/></ItemSet>
</Items></PathOfBuilding>"#;

fn check(result: &TestResult) {
    assert!(result.is_ok(), "{result:?}");
}

/// A session with the `PoE` 1 game data of `data_dir` and the build of `xml`.
fn session(
    fixture: &DesktopFixture,
    data_dir: &Path,
    xml: &str,
) -> Result<BuildSession, Box<dyn std::error::Error>> {
    let root = fixture.root();
    let sessions = Sessions::new(root, pob_session::assets::AssetStore::default());
    sessions.load_game_data(&Ok(data_dir.to_path_buf()));
    let (_, session) = sessions.open(SessionKind::Window, Game::Poe1);
    assert!(
        session
            .status()?
            .session_status
            .loaded_games
            .contains(&Game::Poe1)
    );
    session.import_build(xml)?;
    Ok(session)
}

/// A session with the `PoE` 1 fixture data and a build that allocates the `Brute` notable.
fn brute_session(fixture: &DesktopFixture) -> Result<BuildSession, Box<dyn std::error::Error>> {
    session(
        fixture,
        &fixture.write_game_data(Game::Poe1, "data")?,
        BRUTE_XML,
    )
}

fn show(
    popup: &mut BreakdownPopup,
    tooltip: BreakdownCellTooltip,
    text: &str,
    cx: &mut gpui::Context<BreakdownPopup>,
) {
    let table = BreakdownTableView {
        label: None,
        footer: None,
        columns: vec![BreakdownColumnView {
            label: "Source".to_owned(),
            right: false,
        }],
        rows: vec![vec![BreakdownCellView {
            spans: vec![TextSpan {
                text: text.to_owned(),
                color: None,
            }],
            tooltip: Some(tooltip),
        }]],
    };
    let breakdown = CellBreakdownView {
        label: "Life".to_owned(),
        parts: vec![CellBreakdownPart {
            label: None,
            breakdown: Some(BreakdownView {
                lines: Vec::new(),
                tables: vec![table],
                radius: None,
            }),
            mods: Vec::new(),
            mod_table: None,
        }],
    };
    let anchor = Bounds::new(point(px(190.), px(40.)), size(px(40.), px(20.)));
    popup.show(Some(breakdown), anchor, cx);
}

fn hover_row(visual: &mut VisualTestContext) -> TestResult {
    visual.refresh()?;
    let position = visual.debug_bounds(ROW).ok_or("no breakdown row")?.center();
    visual.simulate_mouse_move(position, None, Modifiers::default());
    visual.run_until_parked();
    Ok(())
}

#[gpui::test]
fn a_passive_edit_refreshes_the_preview_under_the_stationary_pointer(cx: &mut TestAppContext) {
    check(&(|| -> TestResult {
        let fixture = DesktopFixture::new("calcs_node_preview")?;
        let session = brute_session(&fixture)?;
        let session = cx.new(|_| SessionController::from_session(session));
        cx.update(rubigo::init)?;
        let (popup, visual) = cx.add_window_view(|_, cx| BreakdownPopup::new(session.clone(), cx));
        let node = BreakdownCellTooltip::PassiveNode { node_id: NODE };
        popup.update(visual, |popup, cx| show(popup, node.clone(), "Brute", cx));
        hover_row(visual)?;
        let shown = |visual: &VisualTestContext| {
            popup.read_with(visual, |popup, cx| popup.current_preview(cx).cloned())
        };
        let before = shown(visual).ok_or("no preview")?;
        session.update(visual, |session, cx| {
            session.run_edit(|session| session.toggle_passive_node(NODE, 0), cx);
        });
        visual.run_until_parked();
        let after = shown(visual).ok_or("no preview after edit")?;
        assert_ne!(after, before);

        popup.update(visual, |popup, cx| show(popup, node, "Brute (updated)", cx));
        visual.refresh()?;
        visual.run_until_parked();
        assert_eq!(shown(visual), Some(after));
        Ok(())
    })());
}

#[gpui::test]
fn a_breakdown_item_card_stays_visible_over_its_source(cx: &mut TestAppContext) {
    check(&(|| -> TestResult {
        let fixture = DesktopFixture::new("calcs_item_card_overlap")?;
        let session = brute_session(&fixture)?;
        let session = cx.new(|_| SessionController::from_session(session));
        cx.update(rubigo::init)?;
        let (popup, visual) = cx.add_window_view(|_, cx| BreakdownPopup::new(session, cx));
        popup.update(visual, |popup, cx| {
            show(
                popup,
                BreakdownCellTooltip::Item { item_id: 1 },
                "Iron Ring",
                cx,
            );
        });
        visual.simulate_resize(size(px(640.), px(480.)));
        hover_row(visual)?;
        let cell = visual.debug_bounds(ROW).ok_or("no breakdown cell")?;
        let card = visual.debug_bounds(ITEM_CARD).ok_or("no item card")?;
        assert!(card.left() > cell.right(), "the card fits to the right");

        visual.simulate_resize(size(px(470.), px(480.)));
        visual.refresh()?;
        visual.run_until_parked();
        let cell = visual.debug_bounds(ROW).ok_or("no cell in narrow window")?;
        let position = point(cell.left() + px(2.), cell.center().y);
        // Fail on the first hover loss so a redraw loop cannot hang the test.
        let _hover = visual.update(|_, cx| {
            cx.observe(&popup, |popup, cx| {
                assert!(popup.read(cx).hover.is_some(), "the card cleared its hover");
            })
        });
        visual.simulate_mouse_move(position, None, Modifiers::default());
        for _ in 0..3 {
            visual.refresh()?;
            visual.run_until_parked();
            let card = visual
                .debug_bounds(ITEM_CARD)
                .ok_or("item card flickered")?;
            assert!(card.contains(&position), "the card overlaps the pointer");
        }
        Ok(())
    })());
}

/// A session with an equipped Bloodgrip whose `Pre 3.0.0` variant has another base.
fn bloodgrip_session(fixture: &DesktopFixture) -> Result<BuildSession, Box<dyn std::error::Error>> {
    let mut data = desktop_game_data(Game::Poe1)?;
    let tags = ["amulet", "default"];
    let bases = ["Coral Amulet", "Marble Amulet"].map(|name| item_base(name, "Amulet", &tags));
    data.bases = serde_json::from_value(json!(bases))?;
    let data_dir = fixture.write_game_data_with_tree("data", &desktop_tree(Game::Poe1)?, &data)?;
    session(fixture, &data_dir, BLOODGRIP_XML)
}

#[gpui::test]
fn a_breakdown_item_card_shows_the_base_after_a_variant_edit(cx: &mut TestAppContext) {
    check(&(|| -> TestResult {
        let fixture = DesktopFixture::new("calcs_item_card_base")?;
        let session = bloodgrip_session(&fixture)?;
        let session = cx.new(|_| SessionController::from_session(session));
        cx.update(rubigo::init)?;
        let (popup, visual) = cx.add_window_view(|_, cx| BreakdownPopup::new(session.clone(), cx));
        popup.update(visual, |popup, cx| {
            show(
                popup,
                BreakdownCellTooltip::Item { item_id: 1 },
                "Bloodgrip",
                cx,
            );
        });
        hover_row(visual)?;
        let marble = "item-card-base-Marble Amulet";
        let coral = "item-card-base-Coral Amulet";
        assert!(visual.debug_bounds(marble).is_some());

        session.update(visual, |session, cx| {
            session.run_edit(|session| session.set_item_variant(1, 1), cx);
        });
        visual.run_until_parked();
        assert!(visual.debug_bounds(coral).is_some());
        assert!(visual.debug_bounds(marble).is_none());
        Ok(())
    })());
}

#[gpui::test]
fn clicking_a_passive_node_cell_emits_jump_and_dismisses_the_breakdown(cx: &mut TestAppContext) {
    check(&(|| -> TestResult {
        let fixture = DesktopFixture::new("calcs_node_click_jump")?;
        let session = brute_session(&fixture)?;
        let session = cx.new(|_| SessionController::from_session(session));
        cx.update(rubigo::init)?;
        let (popup, visual) = cx.add_window_view(|_, cx| BreakdownPopup::new(session, cx));
        let jumped = std::rc::Rc::new(std::cell::Cell::new(None));
        let dismissed = std::rc::Rc::new(std::cell::Cell::new(false));
        let jumped_rx = std::rc::Rc::clone(&jumped);
        let dismissed_rx = std::rc::Rc::clone(&dismissed);
        let _subs = visual.update(|_, cx| {
            (
                cx.subscribe(&popup, move |_, event: &JumpToPassiveNode, _| {
                    jumped_rx.set(Some(event.0));
                }),
                cx.subscribe(&popup, move |_, _: &DismissBreakdown, _| {
                    dismissed_rx.set(true);
                }),
            )
        });
        popup.update(visual, |popup, cx| {
            show(
                popup,
                BreakdownCellTooltip::PassiveNode { node_id: NODE },
                "Brute",
                cx,
            );
        });
        visual.refresh()?;
        let position = visual.debug_bounds(ROW).ok_or("no breakdown row")?.center();
        visual.simulate_mouse_down(position, gpui::MouseButton::Left, Modifiers::default());
        visual.run_until_parked();
        assert_eq!(jumped.get(), Some(NODE));
        assert!(dismissed.get());
        Ok(())
    })());
}

struct CellFocusHost {
    focus: gpui::FocusHandle,
    cells: super::super::cells::CellFocus,
}

impl gpui::Render for CellFocusHost {
    fn render(
        &mut self,
        _: &mut gpui::Window,
        _: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        use gpui::IntoElement;
        crate::widgets::keywords::test_support::inspect_root(
            &self.focus,
            [self.cells.popup().clone().into_any_element()],
        )
    }
}

fn two_breakdown_cells(
    fixture: &DesktopFixture,
) -> Result<(BuildSession, String, String), Box<dyn std::error::Error>> {
    use pob_build::CalcsSkillTarget;

    let data = desktop_game_data(Game::Poe1)?;
    let mut tree = desktop_tree(Game::Poe1)?;
    if let Some(node) = tree.nodes.iter_mut().find(|node| node.id == NODE) {
        node.stats.push("10% increased maximum Life".to_owned());
    }
    let data_dir = fixture.write_game_data_with_tree("data", &tree, &data)?;
    let raw_session = session(fixture, &data_dir, BRUTE_XML)?;
    let target = CalcsSkillTarget::default();
    let inspected = raw_session.inspect_calcs(&target, None)?;
    let cell_ids: Vec<String> = inspected
        .sections
        .iter()
        .flat_map(|s| &s.sub_sections)
        .flat_map(|sub| &sub.rows)
        .flat_map(|row| &row.cells)
        .filter_map(|cell| cell.id.as_ref())
        .filter(|id| {
            raw_session
                .inspect_calcs(&target, Some(id))
                .ok()
                .and_then(|view| view.cell_breakdown)
                .is_some()
        })
        .cloned()
        .collect();
    assert!(
        cell_ids.len() >= 2,
        "fixture build has two breakdown cells: {cell_ids:?}"
    );
    Ok((raw_session, cell_ids[0].clone(), cell_ids[1].clone()))
}

fn hover_cell(
    host: &gpui::Entity<CellFocusHost>,
    id: &str,
    hovered: bool,
    anchor: Bounds<gpui::Pixels>,
    visual: &mut VisualTestContext,
) {
    visual.update(|window, cx| {
        host.update(cx, |host, cx| {
            host.cells
                .on_hover(id, hovered, anchor, Some(window), cx, |host| {
                    &mut host.cells
                });
        });
    });
}

#[gpui::test]
fn locked_unpinned_breakdown_ignores_other_cell_hovers_until_unlock(cx: &mut TestAppContext) {
    check(&(|| -> TestResult {
        use std::sync::Arc;

        use pob_build::CalcsSkillTarget;

        use super::super::cells::CellFocus;
        use super::super::inspection::{CalcsSource, InspectQuery};
        use crate::widgets::keywords::set_glossary;
        use crate::widgets::keywords::test_support::{hold_alt, release_alt, settle};

        let fixture = DesktopFixture::new("calcs_unpinned_lock")?;
        let (raw_session, first_id, second_id) = two_breakdown_cells(&fixture)?;
        let session = cx.new(|_| SessionController::from_session(raw_session));
        cx.update(rubigo::init)?;
        cx.update(crate::widgets::keywords::bind_keys);
        let glossary = Arc::new(pob_fixtures::keywords(Game::Poe1)?);
        let (host, visual) = cx.add_window_view(|window, cx| {
            set_glossary(window, Some(glossary), cx);
            let focus = cx.focus_handle();
            window.focus(&focus, cx);
            let cells = CellFocus::new(session.clone(), cx, |host: &mut CellFocusHost| {
                &mut host.cells
            });
            CellFocusHost { focus, cells }
        });
        visual.update(|window, _| window.activate_window());
        settle(visual);

        let query = InspectQuery {
            source: CalcsSource::Active,
            target: CalcsSkillTarget::default(),
            revision: session.read_with(visual, |session, _| session.build_revision()),
        };
        let anchor_a = Bounds::new(point(px(20.), px(20.)), size(px(40.), px(20.)));
        let anchor_b = Bounds::new(point(px(20.), px(60.)), size(px(40.), px(20.)));
        host.update(visual, |host, cx| {
            host.cells
                .set_query(Some(query), cx, |host| &mut host.cells);
        });
        hover_cell(&host, &first_id, true, anchor_a, visual);
        settle(visual);

        visual.simulate_resize(size(px(640.), px(48.)));
        settle(visual);
        let popup = host.read_with(visual, |host, _| host.cells.popup().clone());
        let first_breakdown = popup
            .read_with(visual, |popup, _| popup.breakdown().cloned())
            .ok_or("first breakdown loaded")?;
        let (scrolled, version_before) = popup.update(visual, |popup, _| {
            let max_y = popup.scroll.max_offset().y;
            assert!(
                max_y > px(0.),
                "short window makes the breakdown scrollable"
            );
            let offset = point(px(0.), -max_y.min(px(20.)));
            popup.scroll.set_offset(offset);
            (offset, popup.content_version)
        });

        // Hold Alt to lock the unpinned breakdown, then move off cell A and across cell B.
        hold_alt(visual);
        assert!(popup.read_with(visual, |popup, _| popup.is_unpinned_locked()));
        hover_cell(&host, &first_id, false, anchor_a, visual);
        hover_cell(&host, &second_id, true, anchor_b, visual);
        settle(visual);

        let (still_breakdown, version_while_locked, scroll_while_locked) =
            popup.read_with(visual, |popup, _| {
                (
                    popup.breakdown().cloned(),
                    popup.content_version,
                    popup.scroll.offset(),
                )
            });
        assert_eq!(still_breakdown.as_ref(), Some(&first_breakdown));
        assert_eq!(version_while_locked, version_before);
        assert_eq!(scroll_while_locked, scrolled);

        // Releasing Alt unlocks and loads the live hovered cell B at anchor_b.
        release_alt(visual);
        settle(visual);
        let (after_unlock, anchor_after_unlock) = popup.read_with(visual, |popup, _| {
            (popup.breakdown().cloned(), popup.anchor)
        });
        assert!(!popup.read_with(visual, |popup, _| popup.is_unpinned_locked()));
        assert_ne!(after_unlock.as_ref(), Some(&first_breakdown));
        assert!(after_unlock.is_some());
        assert_eq!(anchor_after_unlock, anchor_b);

        // Locking cell B, leaving it, and releasing Alt clears the popup.
        hold_alt(visual);
        assert!(popup.read_with(visual, |popup, _| popup.is_unpinned_locked()));
        hover_cell(&host, &second_id, false, anchor_b, visual);
        settle(visual);
        assert!(popup.read_with(visual, |popup, _| popup.breakdown().is_some()));
        release_alt(visual);
        settle(visual);
        assert!(popup.read_with(visual, |popup, _| popup.breakdown().is_none()));

        // These holds took no time, so they were taps: each pinned its breakdown. A tap with no
        // breakdown closes them.
        assert!(visual.debug_bounds("tooltip-pin-1").is_some());
        hold_alt(visual);
        release_alt(visual);
        assert!(visual.debug_bounds("tooltip-pin-0").is_none());
        Ok(())
    })());
}
