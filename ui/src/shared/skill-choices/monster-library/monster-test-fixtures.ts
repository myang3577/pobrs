// Test fixtures read clearer inline.
/* oxlint-disable unicorn/no-null */

import type { MonsterOption } from "../../../backend/types/skill-choices";

/** A PoE 2 beast with the given fields changed. */
function makeMonster(overrides: Partial<MonsterOption>): MonsterOption {
  return {
    armour: 0.5,
    attack_time: 1,
    base_movement_speed: 35,
    block_chance: 0,
    category: "Beast",
    chaos_resist: 0,
    cold_resist: 0,
    companion_reservation: 30,
    damage: 1,
    energy_shield: null,
    evasion: 0.2,
    fire_resist: 0,
    id: "wolf",
    itemised_corpse: false,
    life: 2,
    lightning_resist: 0,
    name: "Great Wolf",
    recommended: true,
    skill_names: ["Bite"],
    spawn_locations: ["The Den"],
    spectre_reservation: 50,
    spell_block_chance: 0,
    ...overrides,
  };
}

export { makeMonster };
