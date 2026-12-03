// Demo fixtures mirror the JSON that the Rust commands return, including field order.
/* oxlint-disable eslint/sort-keys */

import type { Game, GemColor, GemOption } from "../types";

function active(name: string, color: GemColor, tags: readonly string[]): GemOption {
  return {
    name,
    gem_id: `Gems/${name.replaceAll(/\W/gu, "")}`,
    skill_id: name.replaceAll(/\W/gu, ""),
    is_support: false,
    color,
    default_level: 20,
    tags,
  };
}

function support(name: string, color: GemColor, tags: readonly string[]): GemOption {
  const base = active(name, color, tags);
  return {
    ...base,
    default_level: 5,
    gem_id: `${base.gem_id}Support`,
    is_support: true,
    skill_id: `${base.skill_id}Support`,
  };
}

const POE1_GEMS: readonly GemOption[] = [
  active("Cleave", "str", ["attack", "area", "melee", "strength"]),
  active("Fireball", "int", ["spell", "projectile", "fire", "intelligence"]),
  active("Arc", "int", ["spell", "chaining", "lightning", "intelligence"]),
  active("Spectral Throw", "dex", ["attack", "projectile", "dexterity"]),
  active("Vaal Grace", "none", ["aura", "vaal"]),
  support("Added Fire Damage Support", "int", ["support", "fire"]),
  support("Melee Physical Damage Support", "str", ["support", "melee"]),
  support("Faster Attacks Support", "dex", ["support", "attack"]),
];

const POE2_GEMS: readonly GemOption[] = [
  active("Ball Lightning", "int", ["spell", "projectile", "lightning"]),
  active("Falling Thunder", "dex", ["attack", "melee", "lightning"]),
  active("Hammer of the Gods", "str", ["attack", "melee", "slam"]),
  active("Defiance", "none", ["buff", "persistent"]),
  support("Chain I", "none", ["support", "chaining"]),
  support("Fire Infusion", "int", ["support", "fire"]),
  support("Rapid Attacks I", "dex", ["support", "attack"]),
];

/** Sample gems, sorted like the Rust command: name, then active before support. */
function mockGems(game: Game): readonly GemOption[] {
  let gems = POE1_GEMS;
  if (game === "poe2") {
    gems = POE2_GEMS;
  }
  return gems.toSorted(
    (left, right) =>
      left.name.localeCompare(right.name) || Number(left.is_support) - Number(right.is_support),
  );
}

export { mockGems };
