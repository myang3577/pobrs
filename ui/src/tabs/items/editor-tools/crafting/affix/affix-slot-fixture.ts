// Affix pools of a crafted ring for the affix drop-down and Add Modifier tests.

import type { AffixGroupOption, ItemAffixPool } from "../../../../../backend/types";

const LIFE: AffixGroupOption = {
  affix_type: "prefix",
  display_label: "+(100-109) to maximum Life",
  group: "IncreasedLife",
  mod_tags: ["life"],
  source: "explicit",
  tiers: [
    {
      affix_name: "Athlete's",
      id: "Life9",
      level: 84,
      lines: ["+(100-109) to maximum Life"],
      weight: 1,
    },
    {
      affix_name: "Virile",
      id: "Life8",
      level: 64,
      lines: ["+(70-79) to maximum Life"],
      weight: 1,
    },
  ],
};

const ARMOUR: AffixGroupOption = {
  affix_type: "prefix",
  display_label: "+(130-160) to Armour",
  group: "Armour",
  mod_tags: ["armour"],
  source: "explicit",
  tiers: [
    { affix_name: "Plated", id: "Armour1", level: 1, lines: ["+(130-160) to Armour"], weight: 1 },
  ],
};

const BENCH_LIFE: AffixGroupOption = {
  affix_type: "prefix",
  display_label: "+(45-55) to maximum Life",
  group: "IncreasedLife",
  mod_tags: ["life"],
  source: "master",
  tiers: [
    {
      affix_name: "Upgraded",
      id: "MasterLife",
      level: 1,
      lines: ["+(45-55) to maximum Life"],
      weight: 1,
    },
  ],
};

const STRENGTH: AffixGroupOption = {
  affix_type: "suffix",
  display_label: "+(13-17) to Strength",
  group: "Strength",
  mod_tags: ["attribute"],
  source: "explicit",
  tiers: [
    {
      affix_name: "of the Wrestler",
      id: "Strength2",
      level: 11,
      lines: ["+(13-17) to Strength"],
      weight: 1,
    },
  ],
};

/** The pool of the ring for `groups`. */
function ringPool(groups: readonly AffixGroupOption[]): ItemAffixPool {
  return {
    active_groups: [],
    base_name: "Steel Ring",
    groups,
    item_id: 7,
    item_level: 84,
    max_prefixes: 3,
    max_suffixes: 3,
    prefix_count: 0,
    sources: ["explicit", "master", "essence"],
    suffix_count: 0,
    total_groups: groups.length,
    truncated: false,
  };
}

export { ARMOUR, BENCH_LIFE, LIFE, STRENGTH, ringPool };
