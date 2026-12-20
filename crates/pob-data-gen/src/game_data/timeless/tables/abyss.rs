//! The tables of the Abyss jewel types 7 to 11 (port of `AbyssDataWriter.cs`).
//!
//! Tecrod, Ulaman, Kurgal, and Amanamu (`ABYS`) have, for each base jewel socket and seed, the
//! passives of the socket walk and their changes. Zorath (`ABYN`) has the changes of every passive
//! it can change for each seed, then (`ASCS`) the notable of each ascendancy walk.

use super::Generator;
use super::abyss_walk::{ABYSS_SIZE, ascendancies, ascendancy_walk, socket_walk};
use super::alternates::Jewel;
use super::conquest::RolledAddition;
use super::tree::{Passive, PassiveKind};
use crate::assets::parallel::par_try_map;

/// The jewel type of Zorath, the only Abyss table by passive.
pub(super) const ZORATH: u32 = 11;

/// The seeds of every Abyss jewel type.
const SEEDS: std::ops::RangeInclusive<u16> = 100..=8000;

const FORMAT_VERSION: u8 = 1;
const REPLACEMENT: u8 = 1;
const ADDITION: u8 = 2;

fn narrow<T: TryFrom<usize>>(value: usize, what: &str) -> Result<T, String> {
    T::try_from(value).map_err(|_| format!("too many {what}: {value}"))
}

fn passive_id(passive: &Passive) -> Result<[u8; 2], String> {
    u16::try_from(passive.id)
        .map(u16::to_le_bytes)
        .map_err(|_| format!("passive id {} does not fit two bytes", passive.id))
}

/// One component: its type, local id, and stat rolls (`WriteComponent`).
fn write_component(out: &mut Vec<u8>, kind: u8, local: u8, rolls: &[i32]) -> Result<(), String> {
    out.extend([kind, local, narrow(rolls.len(), "stat rolls")?]);
    for roll in rolls {
        let roll = i16::try_from(*roll).map_err(|_| format!("stat roll {roll} does not fit"))?;
        out.extend(roll.to_le_bytes());
    }
    Ok(())
}

fn header(magic: [u8; 4], jewel_type: u32) -> Result<Vec<u8>, String> {
    let mut out = magic.to_vec();
    out.push(FORMAT_VERSION);
    out.push(narrow(
        usize::try_from(jewel_type).map_err(|err| err.to_string())?,
        "jewel types",
    )?);
    for value in [*SEEDS.start(), *SEEDS.end(), 1] {
        out.extend(value.to_le_bytes());
    }
    Ok(out)
}

impl Generator<'_> {
    /// The change of one passive by one jewel (`WriteModification`).
    fn write_change(
        &self,
        out: &mut Vec<u8>,
        passive: &Passive,
        jewel: Jewel,
    ) -> Result<(), String> {
        let ids = &self.local_ids[(jewel.rules.jewel_type - 1) as usize];
        let conquest = self.conquest(passive, jewel);
        let write_additions = |out: &mut Vec<u8>, additions: &[RolledAddition<'_>]| {
            additions.iter().try_for_each(|addition| {
                write_component(
                    out,
                    ADDITION,
                    ids.local(addition.addition.index)?,
                    &addition.rolls,
                )
            })
        };
        if conquest.is_replaced() {
            let replacement = conquest.replace()?;
            out.push(narrow(1 + replacement.additions.len(), "components")?);
            let local = ids.local(replacement.passive.index + self.addition_count)?;
            write_component(out, REPLACEMENT, local, &replacement.rolls)?;
            write_additions(out, &replacement.additions)
        } else {
            let additions = conquest.augment()?;
            out.push(narrow(additions.len(), "components")?);
            write_additions(out, &additions)
        }
    }

    /// The table of Tecrod, Ulaman, Kurgal, or Amanamu (`GenerateSocketDependent`).
    pub(super) fn abyss_sockets(&self, jewel_type: u32) -> Result<Vec<u8>, String> {
        let mut sockets: Vec<&Passive> = self
            .tree
            .base_sockets()
            .iter()
            .filter_map(|id| self.tree.get(*id))
            .collect();
        sockets.sort_by_key(|socket| socket.id);
        let blocks = par_try_map(&sockets, |_, socket| {
            let mut block = Vec::new();
            for seed in SEEDS.map(u32::from) {
                let jewel = Jewel::new(jewel_type, seed)?;
                let affected: Vec<&Passive> = socket_walk(&self.tree, socket, seed)
                    .into_iter()
                    .filter(|passive| self.conquest(passive, jewel).can_modify())
                    .collect();
                block.push(narrow(affected.len(), "passives of a walk")?);
                for passive in affected {
                    block.extend(passive_id(passive)?);
                    self.write_change(&mut block, passive, jewel)?;
                }
            }
            Ok(block)
        })?;
        let mut out = header(*b"ABYS", jewel_type)?;
        out.push(narrow(sockets.len(), "jewel sockets")?);
        out.push(ABYSS_SIZE);
        for socket in &sockets {
            out.extend(passive_id(socket)?);
        }
        out.extend(blocks.concat());
        Ok(out)
    }

    /// The table of Zorath (`GeneratePathDependentChanges`).
    pub(super) fn abyss_passives(&self) -> Result<Vec<u8>, String> {
        let sample = Jewel::new(ZORATH, u32::from(*SEEDS.start()))?;
        let mut passives: Vec<&Passive> = self
            .tree
            .passives()
            .iter()
            .filter(|passive| {
                is_zorath_candidate(passive) && self.conquest(passive, sample).can_modify()
            })
            .collect();
        passives.sort_by_key(|passive| passive.id);
        let blocks = par_try_map(&passives, |_, passive| {
            let mut block = Vec::new();
            for seed in SEEDS.map(u32::from) {
                self.write_change(&mut block, passive, Jewel::new(ZORATH, seed)?)?;
            }
            Ok(block)
        })?;
        let mut out = header(*b"ABYN", ZORATH)?;
        out.extend(narrow::<u16>(passives.len(), "passives")?.to_le_bytes());
        for passive in &passives {
            out.extend(passive_id(passive)?);
        }
        out.extend(blocks.concat());
        self.write_ascendancy_walks(&mut out)?;
        Ok(out)
    }

    /// The notable of each ascendancy walk of each seed (`WriteAscendancySelections`).
    fn write_ascendancy_walks(&self, out: &mut Vec<u8>) -> Result<(), String> {
        let names = ascendancies(&self.tree);
        out.extend(b"ASCS");
        out.extend(narrow::<u16>(names.len(), "ascendancies")?.to_le_bytes());
        for name in names {
            out.push(narrow(name.len(), "name bytes")?);
            out.extend(name.as_bytes());
            for seed in SEEDS.map(u32::from) {
                let selected = ascendancy_walk(&self.tree, name, seed);
                out.push(narrow(selected.len(), "notables of a walk")?);
                for passive in selected {
                    out.extend(passive_id(passive)?);
                }
            }
        }
        Ok(())
    }
}

/// A passive that Zorath can change: one the socket walk can change, or an ascendancy notable
/// (`IsSpecialCandidate`).
fn is_zorath_candidate(passive: &Passive) -> bool {
    passive.is_abyss_transformable()
        || (passive.kind() == PassiveKind::AscendancyNotable
            && !passive.proxy
            && !passive.mastery
            && !passive.just_icon)
}
