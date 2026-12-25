//! Tests of the Atlas tree canvas on the committed Atlas trees, without art: clicks, hover
//! paths and tooltips, pan, zoom, the fit of one tree, and the text of choice nodes. The tests
//! of the `PoE` 2 Atlas are in [`poe2`], and those of the reminder text of chosen options in
//! [`choice_reminders`].

mod choice_reminders;
mod poe2;

use std::cell::RefCell;
use std::error::Error;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AppContext, Entity, Modifiers, MouseButton, Pixels, Point as GpuiPoint, ScrollDelta,
    ScrollEvent, TestAppContext, VisualTestContext, point, px,
};
use pob_data_gen::tree::atlas::AtlasTreeData;
use pob_session::assets::AssetStore;
use pob_session::settings::bundled_data::development_data_dir;
use pob_session::views::tree::nodes::NodeChoice;
use pob_tree_model::camera::Camera;

use super::{AtlasCanvasData, AtlasCanvasEvent, AtlasMarks, AtlasTreeCanvas};
use crate::tabs::test_support::free_after_test;
use crate::tabs::tree::overlay::tooltip::NodeTooltip;
use crate::tabs::tree::raster::art_cache::TreeArtCache;

type TestResult = Result<(), Box<dyn Error>>;

const START: u32 = 29_045;
/// A choice node with five options.
const CHOICE: u32 = 712;

/// The committed Atlas tree of file `name` without art.
fn data_of(name: &str) -> Result<Arc<AtlasCanvasData>, Box<dyn Error>> {
    let tree = AtlasTreeData::from_path(&development_data_dir().join(name))?;
    let data = AtlasCanvasData::new(&tree, &AssetStore::default(), &TreeArtCache::default())?;
    Ok(Arc::new(data))
}

/// The committed Standard `PoE` 1 Atlas without art.
fn data() -> Result<Arc<AtlasCanvasData>, Box<dyn Error>> {
    data_of("atlas-poe1-3_30.json")
}

/// A canvas in a window, and the events that it sent.
struct Shown<'a> {
    canvas: Entity<AtlasTreeCanvas>,
    cx: &'a mut VisualTestContext,
    events: Rc<RefCell<Vec<AtlasCanvasEvent>>>,
}

impl Shown<'_> {
    fn settle(&mut self) {
        self.cx.run_until_parked();
        self.cx.update(|window, _| window.refresh());
        self.cx.run_until_parked();
    }

    fn camera(&self) -> Result<Camera, &'static str> {
        self.canvas
            .read_with(self.cx, |canvas, _| canvas.view.camera())
            .ok_or("no camera")
    }

    /// The window position of node `id`.
    fn window_point(&self, id: u32) -> Result<GpuiPoint<Pixels>, &'static str> {
        let camera = self.camera()?;
        self.canvas.read_with(self.cx, |canvas, _| {
            let node = canvas.data.graph.node(id).ok_or("no node")?;
            let at = camera.project(node.position);
            #[expect(clippy::cast_possible_truncation, reason = "test view pixels")]
            let at = point(px(at.x as f32), px(at.y as f32));
            Ok(canvas.pointer.origin + at)
        })
    }

    fn click(&mut self, id: u32) -> TestResult {
        let at = self.window_point(id)?;
        self.cx.simulate_click(at, Modifiers::default());
        self.settle();
        Ok(())
    }

    fn hover(&mut self, id: u32) -> TestResult {
        let at = self.window_point(id)?;
        self.cx.simulate_mouse_move(at, None, Modifiers::default());
        Ok(())
    }

    /// The first node next to the start node, and a node next to it that is not.
    fn chain(&self) -> Result<(u32, u32), &'static str> {
        self.canvas.read_with(self.cx, |canvas, _| {
            let graph = &canvas.data.graph;
            graph
                .neighbors(START)
                .find_map(|first| {
                    let second = graph.neighbors(first).find(|&next| next != START)?;
                    Some((first, second))
                })
                .ok_or("no chain")
        })
    }
}

fn show(cx: &mut TestAppContext) -> Result<Shown<'_>, Box<dyn Error>> {
    show_data(cx, data()?)
}

/// A canvas of `data` in a window.
fn show_data(
    cx: &mut TestAppContext,
    data: Arc<AtlasCanvasData>,
) -> Result<Shown<'_>, Box<dyn Error>> {
    cx.update(rubigo::init)?;
    let (canvas, visual) = cx.add_window_view(|_, cx| AtlasTreeCanvas::new(data, cx));
    free_after_test(visual);
    let events = Rc::new(RefCell::new(Vec::new()));
    let seen = Rc::clone(&events);
    visual.update(|window, cx| {
        window.activate_window();
        cx.subscribe(&canvas, move |_, event: &AtlasCanvasEvent, _| {
            seen.borrow_mut().push(*event);
        })
        .detach();
    });
    let mut shown = Shown {
        canvas,
        cx: visual,
        events,
    };
    shown.settle();
    Ok(shown)
}

#[gpui::test]
fn clicking_a_node_tells_the_owner(cx: &mut TestAppContext) {
    let result = check_clicking_a_node_tells_the_owner(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_clicking_a_node_tells_the_owner(cx: &mut TestAppContext) -> TestResult {
    let mut shown = show(cx)?;
    let (first, _) = shown.chain()?;
    shown.click(first)?;
    assert_eq!(
        *shown.events.borrow(),
        [AtlasCanvasEvent::NodeClicked(first)]
    );
    // The start node and the mastery markers are no targets.
    let mastery = shown.canvas.read_with(shown.cx, |canvas, _| {
        let atlas = canvas.data.graph.atlas()?;
        atlas.decorative.iter().copied().min()
    });
    shown.click(START)?;
    shown.click(mastery.ok_or("no mastery")?)?;
    assert_eq!(shown.events.borrow().len(), 1);
    Ok(())
}

#[gpui::test]
fn hovering_a_node_previews_the_path_and_shows_the_tooltip(cx: &mut TestAppContext) {
    let result = check_hovering_a_node_previews_the_path_and_shows_the_tooltip(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_hovering_a_node_previews_the_path_and_shows_the_tooltip(
    cx: &mut TestAppContext,
) -> TestResult {
    let mut shown = show(cx)?;
    let (first, second) = shown.chain()?;
    shown.canvas.update(shown.cx, |canvas, cx| {
        let marks = AtlasMarks {
            allocated: [START].into_iter().collect(),
            ..AtlasMarks::default()
        };
        canvas.set_marks(marks, cx);
        canvas.set_path_preview(move |id| vec![first, id], cx);
    });
    shown.hover(second)?;
    let (hover, path, length, tooltip) = shown.cx.update(|window, cx| {
        shown.canvas.update(cx, |canvas, cx| {
            (
                canvas.hover_marks.hover,
                canvas.hover_marks.path.clone(),
                canvas.pointer.hover.as_ref().map(|hover| hover.path_length),
                canvas.render_tooltip(window, cx).is_some(),
            )
        })
    });
    assert_eq!(hover, Some(second));
    assert_eq!(path, [first, second]);
    assert_eq!(length, Some(2));
    assert!(tooltip, "the hover shows a tooltip");
    let away = shown
        .canvas
        .read_with(shown.cx, |canvas, _| canvas.pointer.origin);
    shown
        .cx
        .simulate_mouse_move(away + point(px(1.), px(1.)), None, Modifiers::default());
    let cleared = shown.cx.update(|window, cx| {
        shown.canvas.update(cx, |canvas, cx| {
            (
                canvas.hover_marks.hover,
                canvas.render_tooltip(window, cx).is_none(),
            )
        })
    });
    assert_eq!(cleared, (None, true));
    Ok(())
}

/// An owner of the canvas that allocates a node on each click, as the Atlas tab does.
struct Owner {
    canvas: Entity<AtlasTreeCanvas>,
    allocated: Vec<u32>,
}

#[gpui::test]
fn the_owner_updates_the_canvas_while_a_node_is_hovered(cx: &mut TestAppContext) {
    let result = check_the_owner_updates_the_canvas_while_a_node_is_hovered(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_the_owner_updates_the_canvas_while_a_node_is_hovered(
    cx: &mut TestAppContext,
) -> TestResult {
    let mut shown = show(cx)?;
    let (first, second) = shown.chain()?;
    let canvas = shown.canvas.clone();
    let owner = shown.cx.update(|_, cx| {
        cx.new(|cx| {
            cx.subscribe(
                &canvas,
                |owner: &mut Owner, _, event: &AtlasCanvasEvent, cx| {
                    let AtlasCanvasEvent::NodeClicked(id) = *event else {
                        return;
                    };
                    owner.allocated.push(id);
                    // The owner is in its own update here. The canvas must not read it.
                    let marks = AtlasMarks {
                        allocated: owner.allocated.iter().copied().collect(),
                        ..AtlasMarks::default()
                    };
                    let allocated = Arc::new(owner.allocated.clone());
                    owner.canvas.update(cx, |canvas, cx| {
                        canvas.set_marks(marks, cx);
                        canvas
                            .set_path_preview(move |id| [allocated.as_slice(), &[id]].concat(), cx);
                    });
                },
            )
            .detach();
            Owner {
                canvas: canvas.clone(),
                allocated: vec![START],
            }
        })
    });
    shown.canvas.update(shown.cx, |canvas, cx| {
        canvas.set_path_preview(|id| vec![id], cx);
    });
    shown.hover(first)?;
    shown.click(first)?;
    let (hover, path) = shown.canvas.read_with(shown.cx, |canvas, _| {
        (canvas.hover_marks.hover, canvas.hover_marks.path.clone())
    });
    assert_eq!(hover, Some(first));
    assert_eq!(path, [START, first, first]);
    assert_eq!(
        owner.read_with(shown.cx, |owner, _| owner.allocated.clone()),
        [START, first]
    );
    shown.hover(second)?;
    Ok(())
}

#[gpui::test]
fn dragging_pans_and_the_wheel_zooms(cx: &mut TestAppContext) {
    let result = check_dragging_pans_and_the_wheel_zooms(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_dragging_pans_and_the_wheel_zooms(cx: &mut TestAppContext) -> TestResult {
    let shown = show(cx)?;
    let fit = shown.camera()?;
    let from = shown.window_point(START)?;
    let to = from + point(px(50.), px(20.));
    let left = MouseButton::Left;
    shown
        .cx
        .simulate_mouse_down(from, left, Modifiers::default());
    shown.cx.simulate_mouse_move(to, left, Modifiers::default());
    shown.cx.simulate_mouse_up(to, left, Modifiers::default());
    let panned = shown.camera()?;
    assert!((panned.offset.x - fit.offset.x - 50.0).abs() < 1e-6);
    assert!((panned.offset.y - fit.offset.y - 20.0).abs() < 1e-6);
    assert!(shown.events.borrow().is_empty(), "a drag clicks nothing");
    shown.cx.simulate_event(ScrollEvent {
        position: to,
        delta: ScrollDelta::Pixels(point(px(0.), px(100.))),
        ..ScrollEvent::default()
    });
    assert!(shown.camera()?.scale > fit.scale);
    shown.canvas.update(shown.cx, AtlasTreeCanvas::fit);
    assert_eq!(shown.camera()?, fit);
    Ok(())
}

/// The unlock lines of `PoE` 2 nodes add to the reminder text of a node; they never replace it.
#[test]
fn poe1_nodes_keep_their_reminder_text() -> TestResult {
    let view = data()?
        .node_view(121, None)
        .ok_or("no Vivid Memories node")?;
    assert!(
        view.reminder_text
            .iter()
            .any(|line| line.contains("Synthesis Map")),
        "{:?}",
        view.reminder_text
    );
    Ok(())
}

#[test]
fn choice_nodes_list_their_options_until_one_is_chosen() -> TestResult {
    let data = data()?;
    let open = data.node_view(CHOICE, None).ok_or("no choice node")?;
    let Some(NodeChoice::Variant { variants }) = &open.choice else {
        return Err("the node offers no options".into());
    };
    assert_eq!(variants.len(), 5);
    assert!(variants.iter().all(|variant| variant.name == open.name));
    let chosen = data.node_view(CHOICE, Some(8618)).ok_or("no choice node")?;
    assert_eq!(chosen.choice, None);
    assert_eq!(
        chosen.stats,
        ["Your Maps have 40% increased chance to contain a Mirage"]
    );
    assert_eq!(data.node_view(START, None), None);
    Ok(())
}

struct AtlasInspectHost {
    focus: gpui::FocusHandle,
    canvas: Entity<AtlasTreeCanvas>,
}

impl gpui::Render for AtlasInspectHost {
    fn render(
        &mut self,
        _: &mut gpui::Window,
        _: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        use gpui::{IntoElement, ParentElement, Styled, div};
        crate::widgets::keywords::test_support::inspect_root(
            &self.focus,
            [div()
                .size_full()
                .child(self.canvas.clone())
                .into_any_element()],
        )
    }
}

#[gpui::test]
fn atlas_tooltip_stays_hidden_while_another_tooltip_is_locked(cx: &mut TestAppContext) {
    let result = check_atlas_tooltip_blocked_by_other(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_atlas_tooltip_blocked_by_other(cx: &mut TestAppContext) -> TestResult {
    use crate::widgets::keywords::test_support::{hold_alt, hover_with_alt, release_alt, settle};
    use crate::widgets::keywords::{TooltipLock, set_glossary};

    cx.update(rubigo::init)?;
    let glossary = Arc::new(pob_fixtures::keywords(pob_core::Game::Poe1)?);
    let atlas_data = data()?;
    let (host, visual) = cx.add_window_view(|window, cx| {
        set_glossary(window, Some(glossary), cx);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        AtlasInspectHost {
            focus,
            canvas: cx.new(|cx| AtlasTreeCanvas::new(atlas_data, cx)),
        }
    });
    visual.update(|window, _| window.activate_window());
    settle(visual);

    let canvas = host.read_with(visual, |host, _| host.canvas.clone());
    let shown = Shown {
        canvas: canvas.clone(),
        cx: visual,
        events: Rc::new(RefCell::new(Vec::new())),
    };
    let (_, second) = shown.chain()?;
    let node_pos = shown.window_point(second)?;

    let mut other = TooltipLock::<()>::default();
    hold_alt(shown.cx);
    shown.cx.update(|window, cx| {
        assert!(other.sync(window, cx, || Some(())).locked);
    });

    hover_with_alt(node_pos, shown.cx);
    let blocked = shown.cx.update(|window, cx| {
        canvas.update(cx, |canvas, cx| canvas.render_tooltip(window, cx).is_none())
    });
    assert!(
        blocked,
        "Atlas tooltip stays hidden while another tooltip is locked"
    );

    other.clear();
    settle(shown.cx);
    let unblocked = shown.cx.update(|window, cx| {
        canvas.update(cx, |canvas, cx| canvas.render_tooltip(window, cx).is_some())
    });
    assert!(
        unblocked,
        "Atlas tooltip can open once the other lock clears"
    );
    release_alt(shown.cx);
    Ok(())
}
