//! The modifier picker: a dialog that asks for a modifier and one of its tiers. The item header
//! adds that tier to the item, and other parts read it as the lowest tier that they accept
//! ([`TargetGroup::requirement`]).

use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AppContext, Context, Div, Entity, Focusable, IntoElement, ParentElement, Render, Styled,
    Subscription, WeakEntity, Window, div, prelude::*, px,
};
use pob_craft::pool::Slot;
use pob_session::crafting::calculator::{TargetGroup, TargetTier};
use rubigo::{Modal, ScrollArea, ScrollAxes, Theme};

use super::click_area::click_area;
use super::pick_list::{PickEvent, PickList, PickRow, closes};
use crate::tabs::craft::state::CraftState;
use crate::widgets::form::muted;

/// Width of the dialog.
const DIALOG_WIDTH: f32 = 860.;
/// Width of the list of tiers.
const TIERS_WIDTH: f32 = 360.;
/// Height of the list of tiers.
const TIERS_HEIGHT: f32 = 480.;

/// Gets the modifier and the position of the tier in [`TargetGroup::tiers`].
type OnPick = Rc<dyn Fn(&mut CraftState, &TargetGroup, usize, &mut Context<CraftState>)>;

/// The dialog. Open it with [`CraftState::open_dialog`].
pub(in crate::tabs::craft) struct ModPicker {
    title: &'static str,
    /// What a click on a tier means.
    help: &'static str,
    state: WeakEntity<CraftState>,
    /// Which modifiers the dialog offers.
    accepts: fn(&TargetGroup) -> bool,
    /// The modifiers, or `None` while they load.
    groups: Option<Arc<[TargetGroup]>>,
    picks: Entity<PickList>,
    selected: Option<usize>,
    on_pick: OnPick,
    _subscriptions: [Subscription; 2],
}

/// The heading of the modifiers of one side.
pub(in crate::tabs::craft) const fn side_name(slot: Option<Slot>) -> &'static str {
    match slot {
        Some(Slot::Prefix) => "Prefixes",
        Some(Slot::Suffix) => "Suffixes",
        None => "Implicit modifiers",
    }
}

/// The rows of the modifiers that `accepts` takes, the implicit ones last. Their keys are the
/// positions in `groups`.
pub(in crate::tabs::craft) fn group_rows(
    groups: &[TargetGroup],
    accepts: fn(&TargetGroup) -> bool,
) -> Vec<PickRow> {
    let accepted = groups.iter().enumerate();
    let accepted = accepted.filter(|(_, group)| accepts(group));
    let (sides, implicits): (Vec<_>, Vec<_>) =
        accepted.partition(|(_, group)| group.slot.is_some());
    let rows = sides.into_iter().chain(implicits);
    rows.map(|(key, group)| PickRow {
        key,
        group: side_name(group.slot).into(),
        art: None,
        title: group.text.clone().into(),
        color: None,
        detail: tier_count(group.tiers.len()).into(),
    })
    .collect()
}

impl ModPicker {
    /// A dialog with the modifiers that `accepts` takes. `title` and `help` say what the user picks
    /// and what a click on a tier means. The dialog closes, then calls `on_pick`.
    pub(in crate::tabs::craft) fn new(
        (title, help): (&'static str, &'static str),
        state: &Entity<CraftState>,
        accepts: fn(&TargetGroup) -> bool,
        on_pick: impl Fn(&mut CraftState, &TargetGroup, usize, &mut Context<CraftState>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let art = state.read(cx).art();
        let picks = cx.new(|cx| PickList::new("craft-mod", art, Vec::new(), window, cx));
        let subscriptions = [
            cx.subscribe(&picks, |picker: &mut Self, _, event, cx| {
                let (PickEvent::Selected(key) | PickEvent::Picked(key)) = *event;
                picker.selected = Some(key);
                cx.notify();
            }),
            cx.observe(state, |picker, state, cx| picker.load(&state, cx)),
        ];
        let mut picker = Self {
            title,
            help,
            state: state.downgrade(),
            accepts,
            groups: None,
            picks,
            selected: None,
            on_pick: Rc::new(on_pick),
            _subscriptions: subscriptions,
        };
        picker.load(state, cx);
        picker
    }

    fn load(&mut self, state: &Entity<CraftState>, cx: &mut Context<Self>) {
        let groups = state.update(cx, CraftState::target_groups);
        let same = match (&self.groups, &groups) {
            (Some(old), Some(new)) => Arc::ptr_eq(old, new),
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }
        let rows = groups
            .as_deref()
            .map_or_default(|groups| group_rows(groups, self.accepts));
        self.groups = groups;
        self.picks.update(cx, |picks, cx| picks.set_rows(rows, cx));
        cx.notify();
    }

    fn pick(&self, tier: usize, cx: &mut Context<Self>) {
        let group = self
            .groups
            .as_ref()
            .zip(self.selected)
            .and_then(|(groups, at)| groups.get(at))
            .cloned();
        let Some(group) = group else {
            return;
        };
        let on_pick = Rc::clone(&self.on_pick);
        let _ = self.state.update(cx, |state, cx| {
            state.close_dialog(cx);
            on_pick(state, &group, tier, cx);
        });
    }

    fn render_tiers(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let column = div().flex_none().w(px(TIERS_WIDTH)).flex().flex_col();
        let Some(groups) = &self.groups else {
            return column.child(muted("Loading the modifiers…", cx));
        };
        let Some(group) = self.selected.and_then(|at| groups.get(at)) else {
            return column.child(muted("Choose a modifier.", cx));
        };
        let scroll = window
            .use_keyed_state(
                ("craft-mod-tiers", self.selected.unwrap_or(0)),
                cx,
                |_, _| gpui::ScrollHandle::new(),
            )
            .read(cx)
            .clone();
        let count = group.tiers.len();
        let tiers: Vec<_> = group
            .tiers
            .iter()
            .enumerate()
            .map(|(at, tier)| Self::render_tier(at, count, tier, cx))
            .collect();
        column.gap(px(10.)).child(muted(self.help, cx)).child(
            div()
                .scroll_area("craft-mod-tiers", ScrollAxes::Vertical, &scroll)
                .max_h(px(TIERS_HEIGHT))
                .flex()
                .flex_col()
                .gap(px(4.))
                .children(tiers),
        )
    }

    fn render_tier(
        at: usize,
        count: usize,
        tier: &TargetTier,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = Theme::get(cx);
        let name = format!("Tier {} of {count}", at + 1);
        let label = format!("{name}: {}", tier.lines.join(", "));
        click_area(
            ("craft-mod-tier", at),
            label,
            theme.controls.button.bg.hover,
            cx,
        )
        .flex_none()
        .px(px(10.))
        .py(px(6.))
        .bg(theme.colors.raised)
        .on_click(cx.listener(move |picker, _, _, cx| picker.pick(at, cx)))
        .child(
            div()
                .flex()
                .justify_between()
                .text_size(theme.text.small)
                .text_color(theme.colors.text_muted)
                .child(name)
                .child(format!("Item level {}", tier.level)),
        )
        .children(tier.lines.iter().cloned())
    }
}

pub(in crate::tabs::craft) fn tier_count(count: usize) -> String {
    if count == 1 {
        "1 tier".to_owned()
    } else {
        format!("{count} tiers")
    }
}

impl Render for ModPicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Modal::new("craft-mod-picker", self.title)
            .w(px(DIALOG_WIDTH))
            .initial_focus(self.picks.focus_handle(cx))
            .on_close(closes(&self.state))
            .child(
                div()
                    .flex()
                    .gap(px(14.))
                    .child(div().flex_1().min_w_0().child(self.picks.clone()))
                    .child(self.render_tiers(window, cx)),
            )
    }
}
