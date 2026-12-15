// Lines of the monster row tooltip (`MinionListControl:AddValueTooltip`, PoE 1 and PoE 2).

// Percent and tenths divisors and two-decimal formats match upstream verbatim.
/* oxlint-disable eslint/no-magic-numbers */

import type { Game } from "../../../../backend/types";
import type { MonsterOption } from "../../../../backend/types/skill-choices";

/** `indent` continues the spawn list under the first `Spawn:` line. */
type MonsterTooltipLineKind = "indent" | "separator" | "text" | "title";

interface MonsterTooltipLine {
  readonly kind: MonsterTooltipLineKind;
  readonly text: string;
}

const SEPARATOR: MonsterTooltipLine = { kind: "separator", text: "" };

function text(value: string): MonsterTooltipLine {
  return { kind: "text", text: value };
}

/** PoE 2 Spirit reservation and category lines. */
function poe2Lines(monster: MonsterOption): readonly MonsterTooltipLine[] {
  const lines: MonsterTooltipLine[] = [];
  if (monster.spectre_reservation !== null) {
    lines.push(text(`Spectre Reservation: ${Math.trunc(monster.spectre_reservation)}`));
  }
  if (monster.companion_reservation !== null) {
    lines.push(text(`Companion Reservation: ${monster.companion_reservation}%`));
  }
  lines.push(text(`Category: ${monster.category}`));
  return lines;
}

function defenceLines(monster: MonsterOption): readonly MonsterTooltipLine[] {
  const lines = [text(`Life Multiplier: x${monster.life.toFixed(2)}`)];
  if (monster.energy_shield !== null) {
    lines.push(text(`Energy Shield: ${Math.trunc(monster.energy_shield * 100)}% of base Life`));
  }
  if (monster.armour !== null) {
    lines.push(text(`Armour Multiplier: x${(1 + monster.armour).toFixed(2)}`));
  }
  if (monster.evasion !== null) {
    lines.push(text(`Evasion Multiplier: x${(1 + monster.evasion).toFixed(2)}`));
  }
  lines.push(
    text(
      `Resistances: ${monster.fire_resist} / ${monster.cold_resist} / ${monster.lightning_resist} / ${monster.chaos_resist}`,
    ),
  );
  return lines;
}

function offenceLines(monster: MonsterOption): readonly MonsterTooltipLine[] {
  const lines = [
    text(`Base Damage: x${monster.damage.toFixed(2)}`),
    text(`Base Attack Speed: ${(1 / monster.attack_time).toFixed(2)}`),
  ];
  if (monster.base_movement_speed !== null) {
    lines.push(text(`Base Movement Speed: ${(monster.base_movement_speed / 10).toFixed(2)}`));
  }
  return lines;
}

function spawnLines(locations: readonly string[]): readonly MonsterTooltipLine[] {
  return locations.map((location, index) => {
    if (index === 0) {
      return text(`Spawn: ${location}`);
    }
    return { kind: "indent", text: location };
  });
}

/**
 * The tooltip of a monster row: name, PoE 2 reservations and category, multipliers, resistances
 * (companion resistances in the beast library), skills, and spawn areas.
 */
function monsterTooltipLines(monster: MonsterOption, game: Game): readonly MonsterTooltipLine[] {
  const lines: MonsterTooltipLine[] = [{ kind: "title", text: monster.name }, SEPARATOR];
  if (game === "poe2") {
    lines.push(...poe2Lines(monster));
  }
  lines.push(...defenceLines(monster), ...offenceLines(monster));
  if (monster.skill_names.length > 0) {
    lines.push(SEPARATOR, ...monster.skill_names.map((name) => text(`Skill: ${name}`)));
  }
  lines.push(SEPARATOR, ...spawnLines(monster.spawn_locations));
  return lines;
}

export { monsterTooltipLines };
