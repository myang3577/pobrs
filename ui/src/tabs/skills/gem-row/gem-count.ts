import type { Game, GemView } from "../../../backend/types";

const NO_SKILLS = 0;

/** Whether the gem row shows `Count:`: a skill gem with an enabled skill (`slot.count.shown`). */
function showsCount(gem: GemView): boolean {
  if (gem.is_support || gem.is_granted) {
    return false;
  }
  return gem.vaal_skills.length === NO_SKILLS || gem.vaal_skills.some((skill) => skill.enabled);
}

/** The kind of value that `Count:` takes: whole numbers in `PoE` 1, any number in `PoE` 2. */
function countValue(game: Game): string {
  if (game === "poe2") {
    return "numeric";
  }
  return "integer";
}

/** The note of the `Count:` field (`slot.count.tooltipFunc`). */
function countTooltip(game: Game): string {
  return [
    `Note: \`count\` ${countValue(game)} value scales the DPS of associated skill by a scalar.`,
    "To be used with totems, minions, shot-gunning of projectiles (e.g., VD, magma-orbs),",
    "multi-hit projectiles (e.g. ball-lightning), traps, mines.",
  ].join("\n");
}

export { countTooltip, showsCount };
