//! Where each slot is in the picture of the equipment, and the sections of the slots that the
//! picture does not have.

use pob_core::Game;
use pob_session::views::items::slots::{EquipmentRow, parse_gear_socket_slot};

/// Gap between the cells of the picture.
pub(super) const CELL_GAP: f32 = 7.;
/// Columns of the picture.
const COLUMNS: u8 = 5;
/// Rows of the picture.
const ROWS: u8 = 7;

/// The cells that a slot takes: its first row and column, and its count of rows and columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Cells {
    row: u8,
    column: u8,
    rows: u8,
    columns: u8,
}

/// The size of a cell in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct CellSize {
    pub(super) width: f32,
    pub(super) height: f32,
}

impl CellSize {
    /// The length of `count` cells of `length` with the gaps between them.
    fn span(length: f32, count: u8) -> f32 {
        f32::from(count) * (length + CELL_GAP) - CELL_GAP
    }

    /// The size of the picture.
    pub(super) fn picture(self) -> (f32, f32) {
        (
            Self::span(self.width, COLUMNS),
            Self::span(self.height, ROWS),
        )
    }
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

    /// The left and the top of the cells in the picture.
    pub(super) fn origin(self, cell: CellSize) -> (f32, f32) {
        (
            f32::from(self.column) * (cell.width + CELL_GAP),
            f32::from(self.row) * (cell.height + CELL_GAP),
        )
    }

    /// The width and the height of the cells.
    pub(super) fn size(self, cell: CellSize) -> (f32, f32) {
        (
            CellSize::span(cell.width, self.columns),
            CellSize::span(cell.height, self.rows),
        )
    }
}

/// The cells of the slot with `label` in the picture of `game`.
fn cells_of(game: Game, label: &str) -> Option<Cells> {
    let bottom = |column| Some(Cells::new(6, column, 1, 1));
    match (game, label) {
        (_, "Weapon 1") => Some(Cells::new(0, 0, 4, 1)),
        (_, "Helmet") => Some(Cells::new(0, 2, 2, 1)),
        (_, "Weapon 2") => Some(Cells::new(0, 4, 4, 1)),
        (_, "Amulet") => Some(Cells::new(1, 3, 1, 1)),
        (_, "Ring 1") => Some(Cells::new(2, 1, 1, 1)),
        (_, "Body Armour") => Some(Cells::new(2, 2, 3, 1)),
        (_, "Ring 2") => Some(Cells::new(2, 3, 1, 1)),
        (_, "Gloves") => Some(Cells::new(4, 0, 2, 2)),
        (_, "Belt") => Some(Cells::new(5, 2, 1, 1)),
        (_, "Boots") => Some(Cells::new(4, 3, 2, 2)),
        (_, "Flask 1") => bottom(0),
        (Game::Poe1, "Flask 2") | (Game::Poe2, "Charm 1") => bottom(1),
        (Game::Poe1, "Flask 3") | (Game::Poe2, "Charm 2") => bottom(2),
        (Game::Poe1, "Flask 4") | (Game::Poe2, "Charm 3") => bottom(3),
        (Game::Poe1, "Flask 5") | (Game::Poe2, "Flask 2") => bottom(4),
        _ => None,
    }
}

/// Slots of `rows` below the picture.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct SlotSection<'a> {
    pub(super) title: &'static str,
    /// Whether the slots are the sockets of items.
    pub(super) sockets: bool,
    pub(super) rows: Vec<&'a EquipmentRow>,
}

/// The slots of `rows` in the picture of `game` with their cells, and the sections of the others.
pub(super) fn arrange(
    game: Game,
    rows: &[EquipmentRow],
) -> (Vec<(&EquipmentRow, Cells)>, Vec<SlotSection<'_>>) {
    let section = |title, sockets| SlotSection {
        title,
        sockets,
        rows: Vec::new(),
    };
    let mut picture = Vec::new();
    let mut gear = section(
        match game {
            Game::Poe1 => "Abyssal sockets",
            Game::Poe2 => "Jewels in items",
        },
        true,
    );
    let mut wickerman = section("Wickerman", false);
    let mut more = section("More slots", false);
    for row in rows {
        if parse_gear_socket_slot(&row.slot).is_some() {
            gear.rows.push(row);
        } else if let Some(cells) = cells_of(game, &row.label) {
            picture.push((row, cells));
        } else if matches!(row.slot.as_str(), "Head" | "Body" | "Arm" | "Leg") {
            wickerman.rows.push(row);
        } else {
            more.rows.push(row);
        }
    }
    let sections = [gear, more, wickerman]
        .into_iter()
        .filter(|section| !section.rows.is_empty())
        .collect();
    (picture, sections)
}

#[cfg(test)]
mod tests {
    use pob_core::Game;
    use pob_session::views::items::slots::{equipment_rows, slots_for_game};

    use super::{CellSize, arrange};

    fn rows(game: Game, extra: &[&str]) -> Vec<super::EquipmentRow> {
        let slots: Vec<String> = slots_for_game(game)
            .iter()
            .chain(extra)
            .map(|slot| (*slot).to_owned())
            .collect();
        equipment_rows(game, &slots, 1)
    }

    #[test]
    fn no_two_slots_of_the_picture_overlap() {
        let cell = CellSize {
            width: 64.,
            height: 52.,
        };
        let (width, height) = cell.picture();
        for game in [Game::Poe1, Game::Poe2] {
            let rows = rows(game, &[]);
            let (picture, _) = arrange(game, &rows);
            assert_eq!(picture.len(), 15, "{game:?}");
            for (at, (row, cells)) in picture.iter().enumerate() {
                let ((x, y), (w, h)) = (cells.origin(cell), cells.size(cell));
                assert!(x + w <= width && y + h <= height, "{row:?} is inside");
                for (other_row, other) in &picture[at + 1..] {
                    let ((ox, oy), (ow, oh)) = (other.origin(cell), other.size(cell));
                    let apart = x + w < ox || ox + ow < x || y + h < oy || oy + oh < y;
                    assert!(apart, "{row:?} and {other_row:?}");
                }
            }
        }
    }

    #[test]
    fn slots_outside_the_picture_have_sections() {
        let rows = rows(Game::Poe1, &["Belt Abyssal Socket 1"]);
        let (_, sections) = arrange(Game::Poe1, &rows);
        let shown: Vec<(&str, Vec<&str>)> = sections
            .iter()
            .map(|section| {
                let slots = section.rows.iter().map(|row| row.slot.as_str());
                (section.title, slots.collect())
            })
            .collect();
        assert_eq!(
            shown,
            [
                ("Abyssal sockets", vec!["Belt Abyssal Socket 1"]),
                ("More slots", vec!["Ring 3", "Graft 1", "Graft 2"]),
                ("Wickerman", vec!["Head", "Body", "Arm", "Leg"]),
            ]
        );
    }
}
