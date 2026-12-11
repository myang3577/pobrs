// Demo fixtures mirror the JSON that the Rust commands return, including null and field order.
/* oxlint-disable eslint/no-ternary, eslint/sort-keys, unicorn/no-null */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { BLANK_SETS, DEMO_SETS } from "./mock-build/sets";
import type {
  BuildView,
  Game,
  MasteryEffectView,
  StatMap,
  TreeGraphView,
  TreeNodeKind,
  TreeNodeView,
} from "./types";
import { parseMockItemControls, parseMockItemCraftState } from "./mock-build/item-controls";
import { EMPTY_TREE_COUNTS } from "./mock-build/sets/snapshots";
import { compatibleSlotsForItem } from "../header/item-slots";
import { demoSkillGroups } from "./mock-build/skill-groups";
import { recalculate } from "./mock-stats";
import { supportedBreakdownStatsForGame } from "./mock-build/breakdown";

const TREE_VERSIONS: Readonly<Record<Game, string>> = { poe1: "3_30", poe2: "0_5" };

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

const TREE_KINDS: readonly TreeNodeKind[] = [
  "start",
  "normal",
  "normal",
  "notable",
  "normal",
  "keystone",
  "normal",
  "socket",
  "mastery",
];

const CLASSES: Readonly<Record<Game, readonly [string, string]>> = {
  poe1: ["Marauder", "Juggernaut"],
  poe2: ["Sorceress", "Stormweaver"],
};

/** The `PoE` 2 demo node whose attribute the user chooses. */
const DEMO_ATTRIBUTE_NODE = 7;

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

const DEMO_MASTERY_EFFECTS: readonly MasteryEffectView[] = [
  { id: 901, stats: ["+50 to maximum Life"] },
  { id: 902, stats: ["+30 to Strength"] },
];

/** A small ring of nodes. The real tree has thousands. */
function demoTree(game: Game): TreeGraphView {
  const nodes = TREE_KINDS.map((kind, index): TreeNodeView => {
    const angle = (index / TREE_KINDS.length) * Math.PI * 2;
    const attribute = game === "poe2" && index + 1 === DEMO_ATTRIBUTE_NODE;
    return {
      // The last node stands in for an ascendancy node.
      ascendancy: index === TREE_KINDS.length - 1,
      ascendancy_name: index === TREE_KINDS.length - 1 ? "Juggernaut" : null,
      choice: attribute ? "attribute" : undefined,
      id: index + 1,
      kind,
      mastery_effects: game === "poe1" && kind === "mastery" ? DEMO_MASTERY_EFFECTS : [],
      name: attribute ? "Attribute" : `${kind} ${index + 1}`,
      stats: [attribute ? "+5 to any Attribute" : `${kind} stat line`],
      x: Math.round(Math.cos(angle) * 400),
      y: Math.round(Math.sin(angle) * 400),
    };
  });
  const edges = nodes.map((node, index): readonly [number, number] => [
    node.id,
    nodes[(index + 1) % nodes.length]?.id ?? node.id,
  ]);
  // The ring is one orbit around the origin. The ascendancy node joins by straight lines.
  const ringNodes = new Set(nodes.filter((node) => !node.ascendancy).map((node) => node.id));
  const arcs = edges
    .filter(([from, to]) => ringNodes.has(from) && ringNodes.has(to))
    .map(([from, to]) => ({
      from: Math.min(from, to),
      radius: 400,
      to: Math.max(from, to),
      x: 0,
      y: 0,
    }));
  return { arcs, edges, nodes, version: TREE_VERSIONS[game] };
}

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
      id: 1,
      is_jewel: false,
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
      id: jewel.id,
      is_jewel: true,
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
  return { anointed_nodes: anointed, timeless_nodes: [], jewel_radii: [] };
}

function demoBuild(game: Game, evaluated: boolean): BuildView {
  const [className, ascendClassName] = CLASSES[game];
  const stats = { ...BASE_STATS, ...GAME_STATS[game] };
  return {
    active_build_name: null,
    allocated_nodes: [1, 2, 3, 4],
    allocation_counts: {
      ascendancy: 0,
      points: 3,
      total: 4,
      budget_points: 3,
      max_points: 123,
      max_ascendancy: 8,
    },
    ascend_class_name: ascendClassName,
    bandit: null,
    can_redo: false,
    can_undo: false,
    class_name: className,
    cluster_graph: { edges: [], nodes: [] },
    tree_annotations: demoTreeAnnotations(game, evaluated),
    tree_version: TREE_VERSIONS[game],
    config: [
      { kind: "text", name: "enemyIsBoss", value: "Pinnacle" },
      { kind: "bool", name: "usePowerCharges", value: "true" },
      { kind: "number", name: "enemyLevel", value: "84" },
    ],
    custom_mod_blocks: [],
    evaluated,
    flags: evaluated ? { Pathfinder: false, ChaosInoculation: false } : {},
    game,
    is_dirty: false,
    jewel_items: DEMO_JEWELS,
    jewel_sockets: [],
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
    level: 90,
    main_socket_group: 1,
    mastery_effects: {},
    node_overrides: [],
    path_attribute: "strength",
    notes: "Demo build notes.\nPassive points: 120",
    pantheon_major: null,
    pantheon_minor: null,
    skills: demoSkillGroups(game, evaluated),
    full_dps_skills: [],
    non_finite_stats: {},
    stats: evaluated ? stats : {},
    strings: evaluated ? { MainSkillName: "Cleave" } : {},
    supported_breakdown_stats: supportedBreakdownStatsForGame(game),
    warnings: [],
    weapon_set1_nodes: [],
    weapon_set2_nodes: [],
    ...DEMO_SETS,
  };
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
    level: 1,
    mastery_effects: {},
    notes: "",
    skills: [],
    // The demo anoint is on an amulet, and a blank build has no items.
    tree_annotations: { anointed_nodes: [], jewel_radii: [], timeless_nodes: [] },
    ...BLANK_SETS,
  };
  return recalculate(blank, { ...BASE_STATS, ...GAME_STATS[game] });
}

export { BASE_STATS, GAME_STATS, TREE_VERSIONS, blankBuild, demoBuild, demoTree };
