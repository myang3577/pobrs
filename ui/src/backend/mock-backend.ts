// Demo fixtures mirror the JSON that the Rust commands return, including null and field order.
/* oxlint-disable eslint/no-ternary, eslint/sort-keys, unicorn/no-null */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// The mock implements the async IpcClient interface without waiting.
/* oxlint-disable typescript/require-await */

import type {
  AppStatus,
  BuildImportSummary,
  BuildView,
  Game,
  IpcClient,
  StatMap,
  TreeGraphView,
  TreeNodeKind,
} from "./types";
import {
  addGem,
  addSkillGroup,
  equipCustomItem,
  exportOf,
  removeSkillGroup,
  setConfig,
  setHeader,
  setMainSocketGroup,
  setSkillGroupFullDps,
  toggleGem,
  toggleGroup,
  unequipSlot,
} from "./mock-edits";
import { previewNodeDiff, recalculate, toggleNode } from "./mock-stats";

const TREE_VERSIONS: Readonly<Record<Game, string>> = { poe1: "3_30", poe2: "0_5" };

const UPSTREAM: Readonly<Record<Game, string>> = {
  poe1: "PathOfBuildingCommunity/PathOfBuilding",
  poe2: "PathOfBuildingCommunity/PathOfBuilding-PoE2",
};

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

interface MockState {
  activeGame: Game;
  build: BuildView | undefined;
  readonly loaded: Set<Game>;
}

/** A small ring of nodes. The real tree has thousands. */
function demoTree(game: Game): TreeGraphView {
  const nodes = TREE_KINDS.map((kind, index) => {
    const angle = (index / TREE_KINDS.length) * Math.PI * 2;
    return {
      id: index + 1,
      kind,
      name: `${kind} ${index + 1}`,
      stats: [`${kind} stat line`],
      x: Math.round(Math.cos(angle) * 400),
      y: Math.round(Math.sin(angle) * 400),
    };
  });
  const edges = nodes.map((node, index): readonly [number, number] => [
    node.id,
    nodes[(index + 1) % nodes.length]?.id ?? node.id,
  ]);
  return { edges, nodes, version: TREE_VERSIONS[game] };
}

function demoBuild(game: Game, evaluated: boolean): BuildView {
  const [className, ascendClassName] = CLASSES[game];
  const stats = { ...BASE_STATS, ...GAME_STATS[game] };
  return {
    allocated_nodes: [1, 2, 3, 4],
    ascend_class_name: ascendClassName,
    bandit: null,
    class_name: className,
    config: [
      { kind: "text", name: "enemyIsBoss", value: "Pinnacle" },
      { kind: "bool", name: "usePowerCharges", value: "true" },
      { kind: "number", name: "enemyLevel", value: "84" },
    ],
    evaluated,
    flags: evaluated ? { Pathfinder: false, ChaosInoculation: false } : {},
    game,
    items: [
      {
        slot: "Ring 1",
        title: "Doom Bite — Steel Ring",
        raw: "Rarity: RARE\nDoom Bite\nSteel Ring\n+10 to Strength",
      },
    ],
    level: 90,
    main_socket_group: 1,
    notes: "Demo build notes.\nPassive points: 120",
    skills: [
      {
        enabled: true,
        include_in_full_dps: false,
        slot: "Weapon 1",
        label: "Main",
        gems: [
          { name_spec: "Cleave", level: 20, quality: 20, enabled: true, count: 1 },
          { name_spec: "Melee Physical Damage", level: 20, quality: 0, enabled: false, count: 1 },
        ],
      },
    ],
    stats: evaluated ? stats : {},
    strings: evaluated ? { MainSkillName: "Cleave" } : {},
    warnings: [],
  };
}

function requireBuild(state: MockState): BuildView {
  if (state.build === undefined) {
    throw new Error("no build is imported");
  }
  return state.build;
}

/** Applies an edit to the active build, recalculates it, and returns the new view. */
function applyEdit(state: MockState, edit: (build: BuildView) => BuildView): BuildView {
  const current = requireBuild(state);
  const baseStats = { ...BASE_STATS, ...GAME_STATS[current.game] };
  const next = recalculate(edit(current), baseStats);
  state.build = next;
  return next;
}

function statusOf(state: MockState): AppStatus {
  const { build } = state;
  return {
    active_build:
      build === undefined
        ? null
        : {
            game: build.game,
            class_name: build.class_name,
            ascend_class_name: build.ascend_class_name,
            level: build.level,
            target_version: null,
          },
    active_game: state.activeGame,
    loaded_games: [...state.loaded],
    poe1: { game: "poe1", target_tree_version: TREE_VERSIONS.poe1, upstream_repo: UPSTREAM.poe1 },
    poe2: { game: "poe2", target_tree_version: TREE_VERSIONS.poe2, upstream_repo: UPSTREAM.poe2 },
  };
}

function importInto(state: MockState, input: string): BuildImportSummary {
  const text = input.trim();
  const minimumShareCodeLength = 16;
  if (!text.startsWith("<") && text.length < minimumShareCodeLength) {
    throw new Error("input is not build XML or a share code");
  }
  const game: Game = text.startsWith("<PathOfBuilding2") ? "poe2" : "poe1";
  const build = demoBuild(game, state.loaded.has(game));
  state.build = build;
  state.activeGame = game;
  const { class_name, ascend_class_name, level, evaluated, stats, warnings } = build;
  return { ascend_class_name, class_name, evaluated, game, level, stats, warnings };
}

function loadInto(state: MockState, game: Game, dir: string): AppStatus {
  if (dir.trim() === "") {
    throw new Error("data directory is empty");
  }
  state.loaded.add(game);
  if (state.build?.game === game) {
    state.build = demoBuild(game, true);
  }
  return statusOf(state);
}

/**
 * In-memory backend for a plain browser and for tests. It returns demo data and does not parse
 * builds: input that starts with `<PathOfBuilding2` selects PoE 2, any other valid input PoE 1.
 */
function createMockClient(): IpcClient {
  const state: MockState = { activeGame: "poe1", build: undefined, loaded: new Set() };
  return {
    addGem: async (input) => applyEdit(state, (build) => addGem(build, input)),
    addSkillGroup: async (label, slot) =>
      applyEdit(state, (build) => addSkillGroup(build, label, slot)),
    equipCustomItem: async (slot, rawText) =>
      applyEdit(state, (build) => equipCustomItem(build, slot, rawText)),
    getAppStatus: async () => statusOf(state),
    getBuildView: async () => state.build,
    getTreeViewportData: async (game) => (state.loaded.has(game) ? demoTree(game) : undefined),
    importBuild: async (input) => importInto(state, input),
    exportBuild: async () => exportOf(requireBuild(state)),
    previewNodeToggle: async (nodeId) => {
      const build = requireBuild(state);
      if (!state.loaded.has(build.game)) {
        throw new Error(`no game data loaded for ${build.game}`);
      }
      return previewNodeDiff(build, nodeId, { ...BASE_STATS, ...GAME_STATS[build.game] });
    },
    removeSkillGroup: async (groupIndex) =>
      applyEdit(state, (build) => removeSkillGroup(build, groupIndex)),
    setBuildHeader: async (input) => applyEdit(state, (build) => setHeader(build, input)),
    setConfigInput: async (name, value) =>
      applyEdit(state, (build) => setConfig(build, name, value)),
    setMainSocketGroup: async (mainSocketGroup) =>
      applyEdit(state, (build) => setMainSocketGroup(build, mainSocketGroup)),
    setSkillGroupFullDps: async (groupIndex, includeInFullDps) =>
      applyEdit(state, (build) => setSkillGroupFullDps(build, groupIndex, includeInFullDps)),
    toggleGem: async (groupIndex, gemIndex) =>
      applyEdit(state, (build) => toggleGem(build, groupIndex, gemIndex)),
    togglePassiveNode: async (nodeId) => applyEdit(state, (build) => toggleNode(build, nodeId)),
    toggleSkillGroup: async (groupIndex) =>
      applyEdit(state, (build) => toggleGroup(build, groupIndex)),
    unequipSlot: async (slot) => applyEdit(state, (build) => unequipSlot(build, slot)),
    updateNotes: async (notes) => applyEdit(state, (build) => ({ ...build, notes })),
    loadGameData: async (game, dir) => loadInto(state, game, dir),
    switchGame: async (game) => {
      state.activeGame = game;
      return statusOf(state);
    },
  };
}

export { createMockClient };
