use super::{CalcsLayout, CardPlacement, LayoutCard, layout_calc_cards, section_width_px};

fn card(id: &str, group: u32, width: u32, height: f32) -> LayoutCard {
    LayoutCard {
        id: id.to_owned(),
        group,
        width,
        height,
    }
}

fn sample_cards() -> Vec<LayoutCard> {
    vec![
        card("SkillSelect", 1, 3, 120.0),
        card("HitDamage", 1, 3, 100.0),
        card("Speed", 1, 1, 80.0),
        card("Crit", 1, 1, 60.0),
        card("Life", 2, 1, 90.0),
        card("Resist", 3, 1, 90.0),
    ]
}

fn place(layout: &CalcsLayout, id: &str) -> Option<CardPlacement> {
    layout.positions.get(id).copied()
}

fn x_of(layout: &CalcsLayout, id: &str) -> Option<f32> {
    place(layout, id).map(|placement| placement.x)
}

#[test]
fn sections_are_230_px_columns_with_8_px_gaps() {
    assert!((section_width_px(1) - 230.0).abs() < f32::EPSILON);
    assert!((section_width_px(3) - 706.0).abs() < f32::EPSILON);
}

#[test]
fn group_2_takes_column_4_and_group_3_column_5_when_5_columns_fit() {
    let layout = layout_calc_cards(&sample_cards(), 1300.0, 900.0);
    let wide = |x: f32, y: f32| Some(CardPlacement { x, y, width: 706.0 });
    let narrow = |x: f32, y: f32| Some(CardPlacement { x, y, width: 230.0 });
    assert_eq!(place(&layout, "SkillSelect"), wide(4.0, 30.0));
    assert_eq!(place(&layout, "HitDamage"), wide(4.0, 158.0));
    assert_eq!(x_of(&layout, "Speed"), Some(4.0));
    assert_eq!(x_of(&layout, "Crit"), Some(242.0));
    assert_eq!(place(&layout, "Life"), narrow(718.0, 30.0));
    assert_eq!(place(&layout, "Resist"), narrow(956.0, 30.0));
}

#[test]
fn group_3_spills_below_group_1_in_a_4_column_view() {
    let layout = layout_calc_cards(&sample_cards(), 1000.0, 800.0);
    assert_eq!(x_of(&layout, "Life"), Some(718.0));
    assert_eq!(place(&layout, "Life").map(|p| p.y), Some(30.0));
    assert_eq!(x_of(&layout, "Resist"), Some(480.0));
    assert!(place(&layout, "Resist").is_some_and(|p| p.y > 260.0));
}

#[test]
fn group_3_stacks_in_column_3_until_it_passes_the_view_height() {
    let cards = [
        card("SkillSelect", 1, 3, 120.0),
        card("Life", 2, 1, 600.0),
        card("Resist", 3, 1, 150.0),
        card("Armour", 3, 1, 150.0),
        card("Evasion", 3, 1, 150.0),
        card("Block", 3, 1, 150.0),
        card("Dodge", 3, 1, 150.0),
    ];
    let layout = layout_calc_cards(&cards, 1000.0, 800.0);
    let xs: Vec<_> = ["Resist", "Armour", "Evasion", "Block", "Dodge"]
        .iter()
        .map(|id| x_of(&layout, id))
        .collect();
    assert_eq!(
        xs,
        [
            Some(480.0),
            Some(480.0),
            Some(480.0),
            Some(480.0),
            Some(242.0)
        ]
    );
}

#[test]
fn narrow_and_portrait_views_spill_groups_2_and_3_into_columns_1_to_3() {
    for (width, height) in [(750.0, 700.0), (960.0, 1200.0)] {
        let layout = layout_calc_cards(&sample_cards(), width, height);
        assert!(x_of(&layout, "Life").is_some_and(|x| x <= 480.0));
        assert!(x_of(&layout, "Resist").is_some_and(|x| x <= 480.0));
    }
}

#[test]
fn the_area_holds_the_shown_columns_and_the_lowest_card() {
    let layout = layout_calc_cards(&sample_cards(), 1300.0, 900.0);
    assert!((layout.total_width - (8.0 + section_width_px(5))).abs() < f32::EPSILON);
    // SkillSelect (120) and HitDamage (100) stack from y 30 with 8 px gaps, then Speed (80).
    assert!((layout.total_height - (30.0 + 128.0 + 108.0 + 88.0 + 4.0)).abs() < f32::EPSILON);
}
