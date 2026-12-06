// Mock cluster jewel crafter mirrors Rust validation and canonical item text generation.
/* oxlint-disable eslint/no-magic-numbers */

import type {
  AffixGroupOption,
  AffixTierOption,
  BuildView,
  ClusterJewelAffixPool,
  ClusterJewelCatalog,
  ClusterJewelCraftSpec,
  ClusterJewelDef,
  ClusterJewelNotableOption,
  ClusterJewelSkillDef,
  Game,
} from "../../types";
import {
  CLUSTER_CATALOG,
  CLUSTER_NOTABLES_BY_SKILL,
  CLUSTER_PREFIXES,
  CLUSTER_SUFFIXES,
} from "./cluster-catalog";
import { addItem } from "../item-pool";

const DEFAULT_CLUSTER_ITEM_LEVEL = 84;
const DEFAULT_CLUSTER_NAME = "Crafted Cluster Jewel";
const MAX_CLUSTER_PREFIXES = 2;
const MAX_CLUSTER_SUFFIXES = 2;

function requirePoe1(game: Game): void {
  if (game !== "poe1") {
    throw new Error("cluster jewels require Path of Exile 1");
  }
}

function resolveClusterAndSkill(
  baseName: string,
  skillId: string,
): { readonly jewel: ClusterJewelDef; readonly skill: ClusterJewelSkillDef } {
  const jewel = CLUSTER_CATALOG.jewels.find(
    (entry) => entry.base_name.toLowerCase() === baseName.trim().toLowerCase(),
  );
  if (jewel === undefined) {
    throw new Error(`unknown cluster jewel base '${baseName}'`);
  }
  const skill = jewel.skills.find(
    (entry) => entry.id.toLowerCase() === skillId.trim().toLowerCase(),
  );
  if (skill === undefined) {
    throw new Error(`unknown cluster jewel skill '${skillId}' for '${jewel.base_name}'`);
  }
  return { jewel, skill };
}

/** Deterministic mock implementation of `cluster_jewel_catalog`. */
function mockClusterJewelCatalog(game: Game): ClusterJewelCatalog {
  requirePoe1(game);
  return CLUSTER_CATALOG;
}

/** Deterministic mock implementation of `cluster_jewel_affixes`. */
function mockClusterJewelAffixes(
  game: Game,
  baseName: string,
  skillId: string,
): ClusterJewelAffixPool {
  requirePoe1(game);
  const { jewel, skill } = resolveClusterAndSkill(baseName, skillId);
  return {
    base_name: jewel.base_name,
    notables: CLUSTER_NOTABLES_BY_SKILL[skill.id] ?? [],
    prefixes: CLUSTER_PREFIXES,
    skill_id: skill.id,
    skill_name: skill.name,
    suffixes: CLUSTER_SUFFIXES,
  };
}

interface ResolvedClusterAffix {
  readonly affixType: "prefix" | "suffix";
  readonly group: string;
  readonly lines: readonly string[];
}

function slotKindOf(affixType: string): "prefix" | "suffix" {
  if (affixType === "suffix") {
    return "suffix";
  }
  return "prefix";
}

function resolveNotables(
  requested: readonly string[],
  pool: readonly ClusterJewelNotableOption[],
  maxNotables: number,
): readonly ResolvedClusterAffix[] {
  if (requested.length > maxNotables) {
    throw new Error(`at most ${maxNotables} notables allowed on this cluster jewel`);
  }
  const seen = new Set<string>();
  return requested.map((entry) => {
    const needle = entry.trim().toLowerCase();
    const matched = pool.find(
      (notable) => notable.id.toLowerCase() === needle || notable.name.toLowerCase() === needle,
    );
    if (matched === undefined) {
      throw new Error(`notable '${entry}' is not rollable on this cluster jewel skill`);
    }
    if (seen.has(matched.id)) {
      throw new Error(`duplicate notable '${entry}'`);
    }
    seen.add(matched.id);
    return {
      affixType: slotKindOf(matched.affix_type),
      group: matched.id,
      lines: [`1 Added Passive Skill is ${matched.name}`],
    };
  });
}

function findExtraAffix(
  affixId: string,
): { readonly group: AffixGroupOption; readonly tier: AffixTierOption } | undefined {
  const needle = affixId.trim();
  for (const group of [...CLUSTER_PREFIXES, ...CLUSTER_SUFFIXES]) {
    const tier = group.tiers.find((entry) => entry.id === needle);
    if (tier !== undefined) {
      return { group, tier };
    }
  }
  return undefined;
}

function resolveExtraAffixes(requested: readonly string[]): readonly ResolvedClusterAffix[] {
  return requested.map((affixId) => {
    const found = findExtraAffix(affixId);
    if (found === undefined) {
      throw new Error(`cluster affix '${affixId}' is not rollable on this cluster jewel`);
    }
    return {
      affixType: slotKindOf(found.group.affix_type),
      group: found.group.group,
      lines: found.tier.lines,
    };
  });
}

function validateBudget(affixes: readonly ResolvedClusterAffix[]): void {
  const groups = new Set<string>();
  for (const affix of affixes) {
    if (groups.has(affix.group)) {
      throw new Error(`duplicate cluster affix group '${affix.group}'`);
    }
    groups.add(affix.group);
  }
  const prefixes = affixes.filter((affix) => affix.affixType === "prefix").length;
  const suffixes = affixes.length - prefixes;
  if (prefixes > MAX_CLUSTER_PREFIXES || suffixes > MAX_CLUSTER_SUFFIXES) {
    throw new Error(
      `cluster jewels allow at most 2 prefixes and 2 suffixes (got ${prefixes}P/${suffixes}S)`,
    );
  }
}

function formatSocketEnchant(sockets: number): readonly string[] {
  if (sockets === 0) {
    return [];
  }
  if (sockets === 1) {
    return ["1 Added Passive Skill is a Jewel Socket"];
  }
  return [`${sockets} Added Passive Skills are Jewel Sockets`];
}

function resolvedTitle(name: string | null | undefined): string {
  const trimmed = name?.trim() ?? "";
  if (trimmed === "") {
    return DEFAULT_CLUSTER_NAME;
  }
  return trimmed;
}

function buildClusterRawText(input: {
  readonly affixes: readonly ResolvedClusterAffix[];
  readonly jewel: ClusterJewelDef;
  readonly skill: ClusterJewelSkillDef;
  readonly spec: ClusterJewelCraftSpec;
}): string {
  const { affixes, jewel, skill, spec } = input;
  const enchants = [
    `Adds ${spec.passive_count} Passive Skills`,
    ...formatSocketEnchant(spec.sockets ?? 0),
    ...skill.enchant,
  ];
  return [
    "Rarity: RARE",
    resolvedTitle(spec.name),
    jewel.base_name,
    `Item Level: ${spec.item_level ?? DEFAULT_CLUSTER_ITEM_LEVEL}`,
    `Implicits: ${enchants.length}`,
    ...enchants.map((line) => `{enchant}${line}`),
    ...affixes.flatMap((affix) => affix.lines),
  ].join("\n");
}

function validateClusterCounts(jewel: ClusterJewelDef, spec: ClusterJewelCraftSpec): void {
  if (spec.passive_count < jewel.min_nodes || spec.passive_count > jewel.max_nodes) {
    throw new Error(
      `${jewel.base_name} requires ${jewel.min_nodes}..=${jewel.max_nodes} passive skills (got ${spec.passive_count})`,
    );
  }
  const sockets = spec.sockets ?? 0;
  if (sockets < 0 || sockets > jewel.max_sockets) {
    throw new Error(
      `${jewel.base_name} allows at most ${jewel.max_sockets} jewel sockets (got ${sockets})`,
    );
  }
}

function socketClusterJewel(
  build: BuildView,
  nodeId: number,
  item: { readonly id: number; readonly title: string },
): BuildView {
  if (!build.jewel_sockets.some((socket) => socket.node_id === nodeId)) {
    throw new Error(`node ${nodeId} is not an allocated jewel socket`);
  }
  return {
    ...build,
    jewel_sockets: build.jewel_sockets.map((socket) => {
      if (socket.node_id === nodeId) {
        return { ...socket, item_id: item.id, item_title: item.title };
      }
      return socket;
    }),
  };
}

function resolveAllClusterAffixes(
  jewel: ClusterJewelDef,
  skill: ClusterJewelSkillDef,
  spec: ClusterJewelCraftSpec,
): readonly ResolvedClusterAffix[] {
  const pool = mockClusterJewelAffixes("poe1", jewel.base_name, skill.id);
  const affixes = [
    ...resolveNotables(spec.notables ?? [], pool.notables, jewel.max_notables),
    ...resolveExtraAffixes(spec.extra_affix_ids ?? []),
  ];
  validateBudget(affixes);
  return affixes;
}

/** Deterministic mock implementation of `craft_cluster_jewel`. */
function mockCraftClusterJewel(build: BuildView, spec: ClusterJewelCraftSpec): BuildView {
  requirePoe1(build.game);
  const { jewel, skill } = resolveClusterAndSkill(spec.base_name, spec.skill_id);
  validateClusterCounts(jewel, spec);
  const affixes = resolveAllClusterAffixes(jewel, skill, spec);
  const added = addItem(build, buildClusterRawText({ affixes, jewel, skill, spec }));
  const created = added.all_items.at(-1);
  if (
    spec.equip_socket_node_id !== undefined &&
    spec.equip_socket_node_id !== null &&
    created !== undefined
  ) {
    return socketClusterJewel(added, spec.equip_socket_node_id, created);
  }
  return added;
}

export { mockClusterJewelAffixes, mockClusterJewelCatalog, mockCraftClusterJewel };
