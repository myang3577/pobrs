//! Where each slot is in the grid of the game inventory, the row of the flasks and the charms, and
//! the sections of the slots that the grid does not have.

use pob_core::Game;
use pob_session::views::items::slots::{EquipmentRow, parse_gear_socket_slot};

/// Gap between the cells of the grid.
pub(super) const CELL_GAP: f32 = 4.;
/// Columns of the grid.
const COLUMNS: u8 = 8;
/// Rows of the grid.
const ROWS: u8 = 6;

/// The length of `count` cells of `cell` with the gaps between them.
fn span(cell: f32, count: u8) -> f32 {
    f32::from(count) * (cell + CELL_GAP) - CELL_GAP
}

/// The width of the grid with cells of `cell`.
pub(in super::super) fn grid_width(cell: f32) -> f32 {
    span(cell, COLUMNS)
}

/// The height of the grid with cells of `cell`.
pub(super) fn grid_height(cell: f32) -> f32 {
    span(cell, ROWS)
}

/// The cells that a slot takes: its first row and column, and its count of rows and columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Cells {
    row: u8,
    column: u8,
    rows: u8,
    columns: u8,
}

impl Cells {
    const fn new(row: u8, column: u8, rows: u8, columns: u8) -> Self {
        Self {
            row,
            column,
            rows,
            columns,
        }
    }

    /// The left and the top of the cells in the grid.
    pub(super) fn origin(self, cell: f32) -> (f32, f32) {
        let offset = |count: u8| f32::from(count) * (cell + CELL_GAP);
        (offset(self.column), offset(self.row))
    }

    /// The width and the height of the cells.
    pub(super) fn size(self, cell: f32) -> (f32, f32) {
        (span(cell, self.columns), span(cell, self.rows))
    }
}

/// The cells of the slot with `label` in the grid.
fn cells_of(label: &str) -> Option<Cells> {
    Some(match label {
        "Weapon 1" => Cells::new(0, 0, 4, 2),
        "Helmet" => Cells::new(0, 3, 2, 2),
        "Weapon 2" => Cells::new(0, 6, 4, 2),
        "Body Armour" => Cells::new(2, 3, 3, 2),
        "Ring 3" => Cells::new(2, 2, 1, 1),
        "Amulet" => Cells::new(2, 5, 1, 1),
        "Ring 1" => Cells::new(3, 2, 1, 1),
        "Ring 2" => Cells::new(3, 5, 1, 1),
        "Graft 1" => Cells::new(4, 0, 2, 1),
        "Gloves" => Cells::new(4, 1, 2, 2),
        "Belt" => Cells::new(5, 3, 1, 2),
        "Boots" => Cells::new(4, 5, 2, 2),
        "Graft 2" => Cells::new(4, 7, 2, 1),
        _ => return None,
    })
}

/// Slots of `rows` below the grid.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct SlotSection<'a> {
    pub(super) title: &'static str,
    pub(super) rows: Vec<&'a EquipmentRow>,
}

/// The places of the slots of a build.
pub(super) struct Arrangement<'a> {
    /// The slots of the grid with their cells.
    pub(super) grid: Vec<(&'a EquipmentRow, Cells)>,
    /// The flasks and the charms, with the width and the height of each in cells.
    pub(super) flasks: Vec<(&'a EquipmentRow, Cells)>,
    pub(super) sections: Vec<SlotSection<'a>>,
}

/// Puts each slot of `rows` of a build of `game` in its place.
pub(super) fn arrange(game: Game, rows: &[EquipmentRow]) -> Arrangement<'_> {
    let section = |title| SlotSection {
        title,
        rows: Vec::new(),
    };
    let (mut grid, mut flasks, mut charms) = (Vec::new(), Vec::new(), Vec::new());
    let mut gear = section(match game {
        Game::Poe1 => "Abyssal sockets",
        Game::Poe2 => "Jewels in items",
    });
    let mut wickerman = section("Wickerman");
    let mut more = section("More slots");
    for row in rows {
        if parse_gear_socket_slot(&row.slot).is_some() {
            gear.rows.push(row);
        } else if let Some(cells) = cells_of(&row.label) {
            grid.push((row, cells));
        } else if row.slot.starts_with("Flask ") {
            flasks.push((row, Cells::new(0, 0, 2, 1)));
        } else if row.slot.starts_with("Charm ") {
            charms.push((row, Cells::new(0, 0, 1, 1)));
        } else if matches!(row.slot.as_str(), "Head" | "Body" | "Arm" | "Leg") {
            wickerman.rows.push(row);
        } else {
            more.rows.push(row);
        }
    }
    // The charms are between the life flask and the mana flask, as in the game.
    let first = flasks.len().min(1);
    flasks.splice(first..first, charms);
    let sections = [gear, more, wickerman]
        .into_iter()
        .filter(|section| !section.rows.is_empty())
        .collect();
    Arrangement {
        grid,
        flasks,
        sections,
    }
}

#[cfg(test)]
mod tests {
    use pob_core::Game;
    use pob_session::views::items::slots::{EquipmentRow, equipment_rows, slots_for_game};

    use super::{arrange, grid_height, grid_width};

    fn rows(game: Game, extra: &[&str]) -> Vec<EquipmentRow> {
        let slots: Vec<String> = slots_for_game(game)
            .iter()
            .chain(extra)
            .map(|slot| (*slot).to_owned())
            .collect();
        equipment_rows(game, &slots, 1)
    }

    #[test]
    fn no_two_slots_of_the_grid_overlap() {
        let cell = 46.;
        let (width, height) = (grid_width(cell), grid_height(cell));
        for (game, count) in [(Game::Poe1, 13), (Game::Poe2, 11)] {
            let rows = rows(game, &[]);
            let grid = arrange(game, &rows).grid;
            assert_eq!(grid.len(), count, "{game:?}");
            for (at, (row, cells)) in grid.iter().enumerate() {
                let ((x, y), (w, h)) = (cells.origin(cell), cells.size(cell));
                assert!(x + w <= width && y + h <= height, "{row:?} is inside");
                for (other_row, other) in &grid[at + 1..] {
                    let ((ox, oy), (ow, oh)) = (other.origin(cell), other.size(cell));
                    let apart = x + w < ox || ox + ow < x || y + h < oy || oy + oh < y;
                    assert!(apart, "{row:?} and {other_row:?}");
                }
            }
        }
    }

    #[test]
    fn the_charms_are_between_the_flasks_and_take_one_cell() {
        let shown = |game| -> Vec<(String, (f32, f32))> {
            let rows = rows(game, &[]);
            let flasks = arrange(game, &rows).flasks;
            flasks
                .into_iter()
                .map(|(row, cells)| (row.slot.clone(), cells.size(46.)))
                .collect()
        };
        assert_eq!(shown(Game::Poe1).len(), 5);
        let poe2 = shown(Game::Poe2);
        assert_eq!(poe2.first(), Some(&("Flask 1".to_owned(), (46., 96.))));
        assert_eq!(poe2.get(1), Some(&("Charm 1".to_owned(), (46., 46.))));
        assert_eq!(poe2.last(), Some(&("Flask 2".to_owned(), (46., 96.))));
    }

    #[test]
    fn slots_outside_the_grid_have_sections() {
        let shown = |game, extra: &[&str]| -> Vec<(&str, Vec<String>)> {
            let rows = rows(game, extra);
            arrange(game, &rows)
                .sections
                .iter()
                .map(|section| {
                    let slots = section.rows.iter().map(|row| row.slot.clone());
                    (section.title, slots.collect())
                })
                .collect()
        };
        let owned = |slots: &[&str]| slots.iter().map(|slot| (*slot).to_owned()).collect();
        assert_eq!(
            shown(Game::Poe1, &["Belt Abyssal Socket 1"]),
            [
                ("Abyssal sockets", owned(&["Belt Abyssal Socket 1"])),
                ("Wickerman", owned(&["Head", "Body", "Arm", "Leg"])),
            ]
        );
        let limbs = [
            "Arm 1",
            "Arm 2",
            "Leg 1",
            "Leg 2",
            "Prospero's Coin 1",
            "Prospero's Coin 2",
        ];
        assert_eq!(shown(Game::Poe2, &[]), [("More slots", owned(&limbs))]);
    }
}
