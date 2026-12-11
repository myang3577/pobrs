// Demo fixtures mirror the JSON that the Rust commands return, including null and field order.
/* oxlint-disable eslint/no-magic-numbers, eslint/sort-keys, unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  BaseItemOption,
  BuildView,
  Game,
  ItemRankStat,
  RankUniquesInput,
  StatMap,
  UniqueItemOption,
  UniqueRankEntry,
  UniqueRankingResult,
} from "../types";
import { slotsForGame } from "../../header/game-metadata";

/** Equipment slot of each item type. It mirrors the Rust mapping for the sample types. */
const SLOT_OF_TYPE: Readonly<Record<string, string>> = {
  Amulet: "Amulet",
  Belt: "Belt",
  Boots: "Boots",
  Bow: "Weapon 1",
  "Body Armour": "Body Armour",
  Charm: "Charm 1",
  Flask: "Flask 1",
  Focus: "Weapon 2",
  Gloves: "Gloves",
  Helmet: "Helmet",
  "One Handed Sword": "Weapon 1",
  Ring: "Ring 1",
  Shield: "Weapon 2",
  Staff: "Weapon 1",
};

function base(name: string, itemType: string, reqLevel: number): BaseItemOption {
  return {
    name,
    label: name,
    base_type_id: null,
    item_type: itemType,
    sub_type: null,
    req_level: reqLevel,
    default_slot: SLOT_OF_TYPE[itemType] ?? null,
    lines: ["Implicits: 0"],
  };
}

const POE1_BASES: readonly BaseItemOption[] = [
  base("Astral Plate", "Body Armour", 62),
  base("Vaal Regalia", "Body Armour", 68),
  base("Hubris Circlet", "Helmet", 69),
  base("Titan Gauntlets", "Gloves", 68),
  base("Two-Toned Boots", "Boots", 68),
  base("Leather Belt", "Belt", 1),
  base("Onyx Amulet", "Amulet", 20),
  base("Steel Ring", "Ring", 1),
  base("Opal Ring", "Ring", 80),
  base("Imperial Bow", "Bow", 60),
  base("Rusted Sword", "One Handed Sword", 1),
  base("Titanium Spirit Shield", "Shield", 65),
  base("Divine Life Flask", "Flask", 50),
  base("Cobalt Jewel", "Jewel", 1),
];

const POE2_BASES: readonly BaseItemOption[] = [
  base("Sleek Jacket", "Body Armour", 1),
  base("Vaal Cuirass", "Body Armour", 65),
  base("Sacrificial Mask", "Helmet", 65),
  base("Rawhide Gloves", "Gloves", 1),
  base("Stone Greaves", "Boots", 1),
  base("Fine Belt", "Belt", 1),
  base("Lapis Amulet", "Amulet", 1),
  base("Iron Ring", "Ring", 1),
  base("Crude Bow", "Bow", 1),
  base("Chiming Staff", "Staff", 1),
  base("Twig Focus", "Focus", 1),
  base("Stone Charm", "Charm", 1),
  base("Lesser Life Flask", "Flask", 1),
  base("Emerald", "Jewel", 1),
];

/** Sample base items, sorted like the Rust command: type, then required level, then name. */
function mockBaseItems(game: Game): readonly BaseItemOption[] {
  let bases = POE1_BASES;
  if (game === "poe2") {
    bases = POE2_BASES;
  }
  return bases.toSorted(
    (left, right) =>
      left.item_type.localeCompare(right.item_type) ||
      left.req_level - right.req_level ||
      left.name.localeCompare(right.name),
  );
}

interface UniqueSpec {
  readonly name: string;
  readonly base: string;
  readonly type: string;
}

function unique(spec: UniqueSpec, lines: readonly string[]): UniqueItemOption {
  return {
    name: spec.name,
    base_name: spec.base,
    base_lines: [],
    item_type: spec.type,
    default_slot: SLOT_OF_TYPE[spec.type] ?? null,
    raw: ["Rarity: UNIQUE", spec.name, spec.base, ...lines].join("\n"),
  };
}

const POE1_UNIQUES: readonly UniqueItemOption[] = [
  unique({ name: "Mageblood", base: "Heavy Belt", type: "Belt" }, [
    "Implicits: 1",
    "(20-30)% increased Stun Duration on Enemies",
    "Magic Utility Flasks applied to you have (40-60)% increased Effect",
    "Magic Utility Flasks cannot be used",
  ]),
  unique({ name: "Headhunter", base: "Leather Belt", type: "Belt" }, [
    "Implicits: 1",
    "+(25-40) to maximum Life",
    "+(40-55) to Strength",
    "+(40-55) to Dexterity",
    "When you Kill a Rare monster, you gain its Modifiers for 20 seconds",
  ]),
  unique({ name: "Astramentis", base: "Stellar Amulet", type: "Amulet" }, [
    "Implicits: 1",
    "+(80-100) to all Attributes",
    "(8-12)% increased Mana Regeneration Rate",
    "-4 to Strength",
  ]),
  unique({ name: "Kalandra's Touch", base: "Ring", type: "Ring" }, [
    "Implicits: 0",
    "Reflects your other Ring",
  ]),
  unique({ name: "Tabula Rasa", base: "Simple Robe", type: "Body Armour" }, [
    "Implicits: 0",
    "Has 6 White Sockets",
  ]),
  unique({ name: "Brutal Restraint", base: "Timeless Jewel", type: "Jewel" }, [
    "Limited to: 1",
    "Commanded leadership over (10000-18000) warriors under Asenath",
  ]),
];

const POE2_UNIQUES: readonly UniqueItemOption[] = [
  unique({ name: "Ingenuity", base: "Heavy Belt", type: "Belt" }, [
    "Implicits: 1",
    "(20-30)% increased Stun Threshold",
    "+(20-30) to Intelligence",
    "(20-30)% increased Rarity of Items found",
  ]),
  unique({ name: "Mageblood", base: "Utility Belt", type: "Belt" }, [
    "Implicits: 1",
    "Charms applied to you have (40-60)% increased Effect",
  ]),
  unique({ name: "Headhunter", base: "Heavy Belt", type: "Belt" }, [
    "Implicits: 0",
    "+(20-30) to Strength",
    "+(20-30) to Dexterity",
    "When you Kill a Rare monster, you gain its Modifiers for 20 seconds",
  ]),
  unique({ name: "Astramentis", base: "Stellar Amulet", type: "Amulet" }, [
    "Implicits: 1",
    "+(10-16) to all Attributes",
  ]),
  unique({ name: "Kalandra's Touch", base: "Ring", type: "Ring" }, [
    "Implicits: 0",
    "Reflects your other Ring",
  ]),
  unique({ name: "Atziri's Foible", base: "Mana Flask", type: "Flask" }, [
    "Implicits: 0",
    "Recover (50-60)% of maximum Mana",
  ]),
];

/** Sample uniques, sorted like the Rust command: name, then base name. */
function mockUniques(game: Game): readonly UniqueItemOption[] {
  let uniques = POE1_UNIQUES;
  if (game === "poe2") {
    uniques = POE2_UNIQUES;
  }
  return uniques.toSorted(
    (left, right) =>
      left.name.localeCompare(right.name) || left.base_name.localeCompare(right.base_name),
  );
}

const RANK_STAT_KEYS: Readonly<Record<ItemRankStat, readonly string[]>> = {
  combined_dps: ["CombinedDPS", "TotalDPS"],
  ehp: ["TotalEHP"],
  es: ["EnergyShield"],
  full_dps: ["FullDPS"],
  life: ["Life"],
};

function slotMatchesUnique(slot: string, entry: UniqueItemOption): boolean {
  const normalized = slot.replace(/ Swap$/u, "");
  if (normalized.startsWith("Ring ")) {
    return entry.item_type === "Ring";
  }
  if (normalized.startsWith("Flask ")) {
    return entry.item_type === "Flask";
  }
  if (normalized.startsWith("Charm ")) {
    return entry.item_type === "Charm";
  }
  if (normalized === "Weapon 1" || normalized === "Weapon 2") {
    return entry.default_slot === "Weapon 1" || entry.default_slot === "Weapon 2";
  }
  return entry.item_type === normalized;
}

function readRankStat(stats: StatMap, stat: ItemRankStat): number {
  for (const key of RANK_STAT_KEYS[stat]) {
    const value = stats[key];
    if (typeof value === "number" && Number.isFinite(value)) {
      return value;
    }
  }
  return 0;
}

function relativeDeltaOf(delta: number, baseline: number): number {
  if (baseline > 0) {
    return delta / baseline;
  }
  return 0;
}

/** Deterministic mock unique ranking for `rankUniquesForSlot`. */
function mockRankUniquesForSlot(
  build: BuildView,
  input: RankUniquesInput,
  evaluateRaw: (slot: string, raw: string) => StatMap,
): UniqueRankingResult {
  const slot = input.slot.trim();
  if (!slotsForGame(build.game).includes(slot)) {
    throw new Error(`invalid ${build.game} item slot '${slot}'`);
  }
  const needle = (input.query ?? "").trim().toLowerCase();
  const typeFilter = (input.itemType ?? "").trim();
  const baseline = readRankStat(build.stats, input.stat);
  const matched = mockUniques(build.game).filter(
    (entry) =>
      slotMatchesUnique(slot, entry) &&
      (typeFilter === "" || entry.item_type === typeFilter) &&
      (needle === "" ||
        entry.name.toLowerCase().includes(needle) ||
        entry.base_name.toLowerCase().includes(needle) ||
        entry.item_type.toLowerCase().includes(needle) ||
        entry.raw.toLowerCase().includes(needle)),
  );
  const totalCandidates = matched.length;
  const entries: UniqueRankEntry[] = matched
    .slice(0, 128)
    .map((entry) => {
      const after = readRankStat(evaluateRaw(slot, entry.raw), input.stat);
      const delta = after - baseline;
      return {
        base_lines: entry.base_lines,
        base_name: entry.base_name,
        delta,
        item_type: entry.item_type,
        name: entry.name,
        raw: entry.raw,
        relative_delta: relativeDeltaOf(delta, baseline),
      };
    })
    .toSorted((left, right) => right.delta - left.delta || left.name.localeCompare(right.name));
  return {
    baseline_value: baseline,
    entries,
    slot,
    stat: input.stat,
    total_candidates: totalCandidates,
    truncated: totalCandidates > 128,
  };
}

export { mockBaseItems, mockRankUniquesForSlot, mockUniques };
