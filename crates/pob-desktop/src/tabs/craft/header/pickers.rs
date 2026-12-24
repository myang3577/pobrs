//! The dialogs of the item header: the base, the item of the build, and the modifier to add.

use gpui::{App, AppContext, Entity, Window};
use pob_craft::method::NotUsable;
use pob_craft::pool::AffixId;
use pob_data_gen::game_data::AffixSource;
use pob_session::BuildView;
use pob_session::crafting::bench::{BenchError, CraftingBench};
use pob_session::crafting::calculator::TargetGroup;
use pob_session::views::items::card::{ItemDisplay, ItemRarity};

use crate::tabs::craft::shared::mod_picker::ModPicker;
use crate::tabs::craft::shared::pick_list::{PickDialog, PickList, PickRow};
use crate::tabs::craft::state::CraftState;
use crate::widgets::item_card::rarity_color;

/// Opens the dialog with every base that a player can craft. While the crafting data loads, the
/// dialog opens when the data is there.
pub(in crate::tabs::craft) fn open_base_picker(
    state: &Entity<CraftState>,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(workbench) = state.read(cx).workbench() else {
        state.update(cx, |state, _| state.set_wants_base(true));
        return;
    };
    let rows = workbench
        .bases
        .iter()
        .enumerate()
        .map(|(key, (_, base))| PickRow {
            key,
            group: base.item_type.clone().into(),
            art: base.base_id.clone(),
            title: base.label.clone().into(),
            color: None,
            detail: base_detail(base.req_level, &base.search_text).into(),
        })
        .collect();
    open_picks(
        state,
        ("Choose a base", "craft-base"),
        rows,
        |state, key, cx| {
            let workbench = state.workbench();
            let base = workbench.and_then(|workbench| Some(workbench.bases.get(key)?.0));
            if let Some(base) = base {
                state.choose_base(base, cx);
            }
        },
        window,
        cx,
    );
}

fn base_detail(level: u32, effects: &str) -> String {
    let effects: Vec<&str> = effects.lines().map(str::trim).collect();
    let effects = effects.join(", ");
    if effects.is_empty() {
        format!("Level {level}")
    } else {
        format!("Level {level} · {effects}")
    }
}

/// Opens the dialog with the items of the build that the page can craft.
pub(in crate::tabs::craft) fn open_build_items(
    state: &Entity<CraftState>,
    window: &mut Window,
    cx: &mut App,
) {
    let session = state.read(cx).session().clone();
    let rows = session.read(cx).build().map_or_else(Vec::new, build_rows);
    open_picks(
        state,
        ("Take an item from the build", "craft-build-item"),
        rows,
        |state, key, cx| {
            if let Ok(id) = u32::try_from(key) {
                state.take_build_item(id, cx);
            }
        },
        window,
        cx,
    );
}

/// The normal, magic, and rare items of `build`: first the equipped ones by slot, then the others.
fn build_rows(build: &BuildView) -> Vec<PickRow> {
    let mut rows: Vec<(Option<&str>, PickRow)> = build
        .all_items
        .iter()
        .filter_map(|item| {
            let display = ItemDisplay::parse(&item.raw, None);
            if display.rarity == ItemRarity::Unique {
                return None;
            }
            let slot = item.equipped_slot.as_deref();
            let row = PickRow {
                key: usize::try_from(item.id).ok()?,
                group: slot.map_or("Not equipped", |_| "Equipped").into(),
                art: item.base_id.clone(),
                title: item.name.clone().into(),
                color: Some(rarity_color(display.rarity, display.art_rarity)),
                detail: slot
                    .or(item.item_type.as_deref())
                    .unwrap_or_default()
                    .to_owned()
                    .into(),
            };
            Some((slot, row))
        })
        .collect();
    rows.sort_by_key(|(slot, _)| (slot.is_none(), *slot));
    rows.into_iter().map(|(_, row)| row).collect()
}

fn open_picks(
    state: &Entity<CraftState>,
    (title, id): (&'static str, &'static str),
    rows: Vec<PickRow>,
    on_pick: fn(&mut CraftState, usize, &mut gpui::Context<CraftState>),
    window: &mut Window,
    cx: &mut App,
) {
    let art = state.read(cx).art();
    let picks = cx.new(|cx| PickList::new(id, art, rows, window, cx));
    let owner = state.downgrade();
    let dialog = cx.new(|cx| PickDialog::new(title, picks, owner, on_pick, cx));
    state.update(cx, |state, cx| state.open_dialog(dialog, cx));
}

/// Opens the dialog that adds a modifier to the item.
pub(in crate::tabs::craft) fn open_mod_picker(
    state: &Entity<CraftState>,
    window: &mut Window,
    cx: &mut App,
) {
    if state.read(cx).bench().is_none() {
        return;
    }
    let dialog = cx.new(|cx| {
        ModPicker::new(
            ("Add a modifier", "Click the tier that the item gets."),
            state,
            |group| group.slot.is_some(),
            |state, group, tier, cx| {
                state.change(|bench| add_tier(bench, group, tier), cx);
            },
            window,
            cx,
        )
    });
    state.update(cx, |state, cx| state.open_dialog(dialog, cx));
}

/// Adds the tier at `tier` of `group`. Of the copies of a modifier, one that rolls comes first,
/// because the item can have only few crafted or desecrated ones.
fn add_tier(bench: &mut CraftingBench, group: &TargetGroup, tier: usize) -> Result<(), BenchError> {
    let engine = bench.game().engine();
    let rolls = |affix: &AffixId| {
        let source = engine.affix(*affix).source;
        !matches!(source, AffixSource::Master | AffixSource::Desecrated)
    };
    let copies = group.tiers.get(tier).map_or(&[][..], |tier| &tier.affixes);
    let (mut copies, others): (Vec<AffixId>, Vec<AffixId>) =
        copies.iter().copied().partition(rolls);
    copies.extend(others);
    let mut error = BenchError::NotUsable(NotUsable::Unknown);
    for affix in copies {
        match bench.set_mod(None, affix) {
            Ok(()) => return Ok(()),
            Err(reason) => error = reason,
        }
    }
    Err(error)
}
