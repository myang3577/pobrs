//! Monster library filtering, sorting, per-level stat calculations, and tooltip formatting.

mod filter;
mod stats;

pub use filter::{
    MONSTER_CATEGORIES, MonsterFilter, MonsterSearchMode, MonsterSortMode, filter_monsters,
    monster_category_icon, monster_category_label, monster_sort_options,
};
pub use stats::{
    ComputedMonsterStats, DEFAULT_MONSTER_GEM_LEVEL, MonsterTooltipLine, compute_monster_stats,
    monster_tooltip_lines,
};

#[cfg(test)]
mod tests {
    use pob_build::{MonsterLevelBase, MonsterLibrary, MonsterLibraryCatalog, MonsterOption};
    use pob_core::Game;
    use pob_data_gen::game_data::MonsterCategory;

    use super::{
        MonsterFilter, MonsterSearchMode, MonsterSortMode, MonsterTooltipLine,
        compute_monster_stats, filter_monsters, monster_sort_options, monster_tooltip_lines,
    };

    fn sample_monster(id: &str, name: &str, life: f64, recommended: bool) -> MonsterOption {
        MonsterOption {
            id: id.to_owned(),
            name: name.to_owned(),
            category: MonsterCategory::Undead,
            spawn_locations: vec!["Act 1".to_owned(), "Act 6".to_owned()],
            skill_names: vec!["Fireball".to_owned()],
            recommended,
            itemized_corpse: false,
            life,
            energy_shield: Some(0.5),
            armor: Some(0.25),
            evasion: None,
            damage: 1.5,
            attack_time: 1.25,
            base_movement_speed: Some(36.0),
            block_chance: 20.0,
            spell_block_chance: 10.0,
            fire_resist: 40.0,
            cold_resist: 20.0,
            lightning_resist: 0.0,
            chaos_resist: 0.0,
            specter_reservation: Some(60.0),
            companion_reservation: Some(35.5),
        }
    }

    #[test]
    fn filters_sorts_computes_stats_and_formats_tooltips() {
        let mut corpse = sample_monster("c", "Corpse", 2.0, true);
        corpse.itemized_corpse = true;
        let regular = sample_monster("r", "Regular", 3.0, true);
        let hidden = sample_monster("h", "Hidden", 4.0, false);
        let all = vec![corpse.clone(), regular, hidden];

        assert_eq!(monster_sort_options(Game::Poe1).len(), 12);
        assert_eq!(monster_sort_options(Game::Poe2).len(), 14);

        let mut filter = MonsterFilter::default();
        let default_vis =
            filter_monsters(&all, &filter, Game::Poe1, MonsterLibrary::Specters, 40.0);
        assert_eq!(default_vis.len(), 2);

        filter.corpses_only = true;
        let corpses = filter_monsters(&all, &filter, Game::Poe1, MonsterLibrary::Specters, 40.0);
        assert_eq!(corpses.len(), 1);
        assert_eq!(corpses[0].id, "c");

        filter.corpses_only = false;
        filter.show_all = true;
        filter.sort_mode = MonsterSortMode::Life;
        filter.search_mode = MonsterSearchMode::Skills;
        filter.query = "fire".to_owned();
        let by_life = filter_monsters(&all, &filter, Game::Poe1, MonsterLibrary::Specters, 40.0);
        assert_eq!(by_life[0].id, "h");

        filter.search_mode = MonsterSearchMode::Both;
        filter.query = "(corpse|hidden) -/^h/".to_owned();
        let grouped = filter_monsters(&all, &filter, Game::Poe1, MonsterLibrary::Specters, 40.0);
        assert_eq!(grouped.len(), 1);
        assert_eq!(grouped[0].id, "c");

        let catalog = MonsterLibraryCatalog {
            monsters: all,
            level_tables: vec![MonsterLevelBase {
                life: 1000.0,
                armor: 100.0,
                evasion: 200.0,
            }],
            es_ratio: 40.0,
        };
        let poe1 = compute_monster_stats(&corpse, Game::Poe1, &catalog, 20);
        assert_eq!(poe1.life, 2000);
        assert_eq!(poe1.energy_shield, 400);
        assert_eq!(poe1.block, "20% / 10%");
        assert_eq!(poe1.movement_speed, "3.6 m/s");

        let poe2 = compute_monster_stats(&corpse, Game::Poe2, &catalog, 20);
        assert_eq!(poe2.life, 1000);
        assert_eq!(poe2.energy_shield, 1000);
        assert_eq!(poe2.armor, 125);
        assert_eq!(poe2.block, "20");

        let tip = monster_tooltip_lines(&corpse, Game::Poe2);
        assert!(tip.contains(&MonsterTooltipLine::Text(
            "Spectre Reservation: 60".to_owned()
        )));
        assert!(tip.contains(&MonsterTooltipLine::Text("Spawn: Act 1".to_owned())));
        assert!(tip.contains(&MonsterTooltipLine::Indent("Act 6".to_owned())));
    }
}
