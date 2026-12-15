// Demo fixtures mirror the JSON that the Rust commands return, including null and field order.
/* oxlint-disable eslint/no-ternary, eslint/sort-keys, unicorn/no-null */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { BLANK_SETS, DEMO_SETS, EMPTY_TREE_COUNTS } from "./mock-build/sets";
import type { BuildView, Game, StatMap } from "./types";
import { DEFAULT_VIEW_STATE, emptyParty, mockVisibleOptions } from "./mock-build/config";
import { MOCK_GOLD_PER_POINT, TREE_VERSIONS, mockProgress } from "./mock-build/passive";
import { classesForGame, slotsForGame } from "../header/game-metadata";
import { parseMockItemControls, parseMockItemCraftState } from "./mock-build/item-controls";
import { supportedBreakdownStatsForGame, withSidebar } from "./mock-build/stats";
import { compatibleSlotsForItem } from "../header/item-slots";
import { demoSkills } from "./mock-build/gems/choices";
import { recalculate } from "./mock-stats";

const BASE_STATS: StatMap = {
  AccuracyHitChance: 95,
  Armour: 15_200,
  AverageHit: 20_905.1,
  AverageDamage: 20_905.1,
  BlockChance: 45,
  ChaosMaximumHitTaken: 8500,
  ChaosResist: -30,
  ColdMaximumHitTaken: 14_000,
  ColdResist: 75,
  CritChance: 48.25,
  CritMultiplier: 2.5,
  Dex: 90,
  EnergyShield: 120,
  EnergyShieldRecharge: 40,
  EffectiveMovementSpeedMod: 1.3,
  Evasion: 1200,
  FireMaximumHitTaken: 14_000,
  FireResist: 75,
  FullDPS: 125_430.5,
  FireResistOverCap: 12,
  HitChance: 100,
  Int: 60,
  Life: 4210,
  LifeUnreserved: 3800,
  LifeRegen: 85.4,
  LightningMaximumHitTaken: 14_000,
  LightningResist: 75,
  Mana: 780,
  ManaUnreserved: 480,
  ManaRegen: 12.3,
  MeleeEvadeChance: 12,
  MovementSpeedMod: 1.3,
  PhysicalDamageReduction: 38,
  PhysicalMaximumHitTaken: 9800,
  Speed: 6,
  Str: 220,
  TotalDPS: 125_430.5,
  TotalEHP: 31_250,
};

const GAME_STATS: Readonly<Record<Game, StatMap>> = {
  poe1: { BleedDPS: 0, IgniteDPS: 3200, SpellBlockChance: 20 },
  poe2: { DeflectChance: 12, SpellSuppressionChance: 0, Spirit: 100, SpiritUnreserved: 40 },
};

const CLASSES: Readonly<Record<Game, readonly [string, string]>> = {
  poe1: ["Marauder", "Juggernaut"],
  poe2: ["Sorceress", "Stormweaver"],
};

/** The id of the first node of the demo tree, which has the kind `start`. */
const CLASS_START_NODE = 1;

const BLANK_CLASSES: Readonly<Record<Game, string>> = { poe1: "Marauder", poe2: "Warrior" };

/** Jewel items in the demo build. The tree has one jewel socket, which the build has not
 * allocated. */
const DEMO_JEWELS: BuildView["jewel_items"] = [
  {
    id: 10,
    raw: "Rarity: RARE\nBrood Eye\nCobalt Jewel\n+25 to Strength",
    title: "Brood Eye — Cobalt Jewel",
  },
  {
    id: 11,
    raw: "Rarity: RARE\nDoom Glint\nCrimson Jewel\n+40 to Armour",
    title: "Doom Glint — Crimson Jewel",
  },
];

/** Text outputs of the demo calculation, with the lists of the Calcs tab. */
const DEMO_STRINGS: Readonly<Record<string, string>> = {
  BuffList: "Blood Rage, Herald of Ash",
  CombatList: "3 Frenzy Charges, Onslaught",
  CurseList: "Vulnerability",
  MainSkillName: "Cleave",
};
function demoAllItems(game: Game): BuildView["all_items"] {
  const ringRaw = "Rarity: RARE\nDoom Bite\nSteel Ring\n+10 to Strength";
  const ringCraft = parseMockItemCraftState(game, ringRaw);
  return [
    {
      compatible_slots: compatibleSlotsForItem({
        baseName: ringCraft.base_name,
        game,
        isJewel: false,
        raw: ringRaw,
      }),
      controls: parseMockItemControls(game, ringRaw),
      craft_state: ringCraft,
      equipped_slot: "Ring 1",
      first_equipped: { item_set: null, label: "Ring 1" },
      id: 1,
      is_jewel: false,
      name: "Doom Bite, Steel Ring",
      raw: ringRaw,
      title: "Doom Bite — Steel Ring",
      used_in_sets: [1],
      used_in_specs: [],
    },
    ...DEMO_JEWELS.map((jewel) => ({
      compatible_slots: [],
      controls: parseMockItemControls(game, jewel.raw),
      craft_state: parseMockItemCraftState(game, jewel.raw),
      equipped_slot: null,
      first_equipped: null,
      id: jewel.id,
      is_jewel: true,
      name: jewel.title.replace(" — ", ", "),
      raw: jewel.raw,
      title: jewel.title,
      used_in_sets: [],
      used_in_specs: [],
    })),
  ];
}

/** The demo amulet anoints notable 4. A build without game data has no annotations. */
function demoTreeAnnotations(game: Game, evaluated: boolean): BuildView["tree_annotations"] {
  const source = game === "poe1" ? "Glyph Charm, Onyx Amulet" : "Glyph Charm";
  const anointed = evaluated ? [{ node_id: 4, name: "notable 4", source }] : [];
  return {
    anointed_nodes: anointed,
    class_start_paths: [],
    jewel_radii: [],
    threshold_sockets: [],
    timeless_nodes: [],
  };
}

function demoBuild(game: Game, evaluated: boolean): BuildView {
  const [className, ascendClassName] = CLASSES[game];
  const stats = { ...BASE_STATS, ...GAME_STATS[game] };
  return withSidebar({
    active_build_name: null,
    allocated_nodes: [1, 2, 3, 4],
    allocation_counts: {
      ascendancy: 0,
      points: 3,
      total: 4,
      budget_points: 3,
      max_points: 123,
      max_ascendancy: 8,
      progress: mockProgress(game, 3),
      gold_per_point: MOCK_GOLD_PER_POINT,
    },
    ascend_class_name: ascendClassName,
    bandit: null,
    can_redo: false,
    can_undo: false,
    character_runes: [],
    equipment_slots: slotsForGame(game).filter(
      (slot) =>
        !["Graft 1", "Graft 2", "Prospero's Coin 1", "Prospero's Coin 2", "Ring 3"].includes(slot),
    ),
    item_cards: {},
    display_item: null,
    class_name: className,
    cluster_graph: { edges: [], nodes: [] },
    tree_annotations: demoTreeAnnotations(game, evaluated),
    tree_version: TREE_VERSIONS[game],
    tree_versions: {
      options: [{ version: TREE_VERSIONS[game], label: TREE_VERSIONS[game].replace("_", ".") }],
      active: TREE_VERSIONS[game],
      target: TREE_VERSIONS[game],
    },
    config: [
      { kind: "text", name: "enemyIsBoss", value: "Pinnacle" },
      { kind: "bool", name: "usePowerCharges", value: "true" },
      { kind: "number", name: "enemyLevel", value: "84" },
    ],
    config_placeholders: [],
    visible_config_options: mockVisibleOptions(game),
    config_condition_sources: {},
    custom_mod_blocks: [],
    evaluated,
    export_party: false,
    view_state: DEFAULT_VIEW_STATE,
    flags: evaluated ? { Pathfinder: false, ChaosInoculation: false } : {},
    game,
    is_dirty: false,
    jewel_items: DEMO_JEWELS,
    jewel_sockets: [],
    unallocated_jewel_sockets: [],
    all_items: demoAllItems(game),
    items: [
      {
        id: 1,
        slot: "Ring 1",
        title: "Doom Bite — Steel Ring",
        raw: "Rarity: RARE\nDoom Bite\nSteel Ring\n+10 to Strength",
        active: true,
        craft_state: parseMockItemCraftState(
          game,
          "Rarity: RARE\nDoom Bite\nSteel Ring\n+10 to Strength",
        ),
      },
    ],
    connected_classes: [className],
    level: 90,
    level_auto: false,
    secondary_ascendancy: 0,
    main_socket_group: 1,
    mastery_effects: {},
    node_notes: {},
    node_overrides: [],
    path_attribute: "strength",
    notes: "Demo build notes.\nPassive points: 120",
    build_planner: { generated_item_text: true },
    party: emptyParty(),
    pantheon_major: null,
    pantheon_minor: null,
    ...demoSkills(game, evaluated),
    full_dps_skills: [],
    non_finite_stats: {},
    stats: evaluated ? stats : {},
    strings: evaluated ? DEMO_STRINGS : {},
    supported_breakdown_stats: supportedBreakdownStatsForGame(game),
    warnings: [],
    weapon_set_nodes: [[], [], []],
    ...DEMO_SETS,
    item_set_slots: { 1: { "Ring 1": 1 }, 2: {} },
  });
}

/** A level 1 build of the starting class with only the class start node. */
function blankBuild(game: Game, evaluated: boolean): BuildView {
  const blank: BuildView = {
    ...demoBuild(game, evaluated),
    allocated_nodes: [CLASS_START_NODE],
    allocation_counts: { ...EMPTY_TREE_COUNTS },
    ascend_class_name: null,
    class_name: BLANK_CLASSES[game],
    config: [],
    custom_mod_blocks: [],
    all_items: [],
    items: [],
    jewel_items: [],
    connected_classes: classesForGame(game).map((entry) => entry.name),
    level: 1,
    level_auto: true,
    mastery_effects: {},
    notes: "",
    skill_choices: null,
    skills: [],
    // The demo anoint is on an amulet, and a blank build has no items.
    tree_annotations: {
      anointed_nodes: [],
      class_start_paths: [],
      jewel_radii: [],
      threshold_sockets: [],
      timeless_nodes: [],
    },
    ...BLANK_SETS,
    item_set_slots: { 1: {} },
  };
  return recalculate(blank, { ...BASE_STATS, ...GAME_STATS[game] });
}

/** The upstream repositories of the games. */
const UPSTREAM: Readonly<Record<Game, string>> = {
  poe1: "PathOfBuildingCommunity/PathOfBuilding",
  poe2: "PathOfBuildingCommunity/PathOfBuilding-PoE2",
};

export { BASE_STATS, GAME_STATS, UPSTREAM, blankBuild, demoBuild };
export { TREE_VERSIONS, demoTree } from "./mock-build/passive/demo-tree";
export { mockConfigOptions } from "./mock-build/config/options";
