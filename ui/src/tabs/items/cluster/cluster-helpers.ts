// Cluster jewel budget limits and item level defaults read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type {
  AffixGroupOption,
  AffixTierOption,
  ClusterJewelAffixPool,
  ClusterJewelCatalog,
  ClusterJewelDef,
  ClusterJewelNotableOption,
  ClusterJewelSkillDef,
  TreeJewelSocketView,
} from "../../../backend/types";

const DEFAULT_CLUSTER_ITEM_LEVEL = 84;
const MAX_CLUSTER_PREFIXES = 2;
const MAX_CLUSTER_SUFFIXES = 2;

interface SelectedExtraAffix {
  readonly affixId: string;
  readonly affixType: "prefix" | "suffix";
  readonly group: string;
  readonly label: string;
  readonly lines: readonly string[];
}

interface AffixSlotCounts {
  readonly prefixes: number;
  readonly suffixes: number;
}

function clampInt(value: number, min: number, max: number): number {
  if (!Number.isFinite(value)) {
    return min;
  }
  return Math.min(max, Math.max(min, Math.trunc(value)));
}

function defaultJewelOf(catalog: ClusterJewelCatalog): ClusterJewelDef | undefined {
  return (
    catalog.jewels.find((jewel) => jewel.base_name === "Large Cluster Jewel") ?? catalog.jewels[0]
  );
}

function findTierInPool(
  pool: ClusterJewelAffixPool | undefined,
  tierId: string,
): { readonly group: AffixGroupOption; readonly tier: AffixTierOption } | undefined {
  if (pool === undefined) {
    return undefined;
  }
  for (const group of [...pool.prefixes, ...pool.suffixes]) {
    const tier = group.tiers.find((entry) => entry.id === tierId);
    if (tier !== undefined) {
      return { group, tier };
    }
  }
  return undefined;
}

function formatSocketEnchantLines(sockets: number): readonly string[] {
  if (sockets === 0) {
    return [];
  }
  if (sockets === 1) {
    return ["1 Added Passive Skill is a Jewel Socket"];
  }
  return [`${sockets} Added Passive Skills are Jewel Sockets`];
}

function clusterTitleOf(name: string): string {
  const trimmed = name.trim();
  if (trimmed === "") {
    return "Crafted Cluster Jewel";
  }
  return trimmed;
}

function buildClusterPreviewText(input: {
  readonly extraAffixes: readonly SelectedExtraAffix[];
  readonly itemLevel: number;
  readonly jewel: ClusterJewelDef | undefined;
  readonly name: string;
  readonly notables: readonly ClusterJewelNotableOption[];
  readonly passiveCount: number;
  readonly skill: ClusterJewelSkillDef | undefined;
  readonly sockets: number;
}): string {
  if (input.jewel === undefined || input.skill === undefined) {
    return "";
  }
  const enchants = [
    `Adds ${input.passiveCount} Passive Skills`,
    ...formatSocketEnchantLines(input.sockets),
    ...input.skill.enchant,
  ];
  return [
    "Rarity: RARE",
    clusterTitleOf(input.name),
    input.jewel.base_name,
    `Item Level: ${input.itemLevel}`,
    `Implicits: ${enchants.length}`,
    ...enchants.map((line) => `{enchant}${line}`),
    ...input.notables.map((notable) => `1 Added Passive Skill is ${notable.name}`),
    ...input.extraAffixes.flatMap((affix) => affix.lines),
  ].join("\n");
}

function countAffixSlots(
  notables: readonly ClusterJewelNotableOption[],
  extras: readonly SelectedExtraAffix[],
): AffixSlotCounts {
  const notableSuffixes = notables.filter((entry) => entry.affix_type === "suffix").length;
  const extraSuffixes = extras.filter((entry) => entry.affixType === "suffix").length;
  const suffixes = notableSuffixes + extraSuffixes;
  return { prefixes: notables.length + extras.length - suffixes, suffixes };
}

function hasSlotRoom(affixType: string, counts: AffixSlotCounts): boolean {
  if (affixType === "suffix") {
    return counts.suffixes < MAX_CLUSTER_SUFFIXES;
  }
  return counts.prefixes < MAX_CLUSTER_PREFIXES;
}

function resolveSelectedNotables(
  pool: ClusterJewelAffixPool | undefined,
  ids: readonly string[],
): readonly ClusterJewelNotableOption[] {
  if (pool === undefined) {
    return [];
  }
  return ids.flatMap((id) => {
    const found = pool.notables.find((entry) => entry.id === id);
    if (found === undefined) {
      return [];
    }
    return [found];
  });
}

function extraSlotKind(affixType: string): "prefix" | "suffix" {
  if (affixType === "suffix") {
    return "suffix";
  }
  return "prefix";
}

function resolveSelectedExtras(
  pool: ClusterJewelAffixPool | undefined,
  ids: readonly string[],
): readonly SelectedExtraAffix[] {
  if (pool === undefined) {
    return [];
  }
  return ids.flatMap((id): readonly SelectedExtraAffix[] => {
    const found = findTierInPool(pool, id);
    if (found === undefined) {
      return [];
    }
    return [
      {
        affixId: found.tier.id,
        affixType: extraSlotKind(found.group.affix_type),
        group: found.group.group,
        label: found.tier.lines.join(" / "),
        lines: found.tier.lines,
      },
    ];
  });
}

function socketOptionsFor(jewel: ClusterJewelDef | undefined): readonly number[] {
  const max = jewel?.max_sockets ?? 0;
  const counts: number[] = [];
  for (let count = 0; count <= max; count += 1) {
    counts.push(count);
  }
  return counts;
}

function filterClusterSkills(
  skills: readonly ClusterJewelSkillDef[],
  search: string,
): readonly ClusterJewelSkillDef[] {
  const needle = search.trim().toLowerCase();
  if (needle === "") {
    return skills;
  }
  return skills.filter(
    (skill) =>
      skill.name.toLowerCase().includes(needle) ||
      skill.enchant.some((line) => line.toLowerCase().includes(needle)),
  );
}

function formatSocketOption(socket: TreeJewelSocketView): string {
  if (socket.item_title !== null) {
    return `${socket.node_name} (#${socket.node_id} · replaces ${socket.item_title})`;
  }
  return `${socket.node_name} (#${socket.node_id})`;
}

export {
  DEFAULT_CLUSTER_ITEM_LEVEL,
  MAX_CLUSTER_PREFIXES,
  MAX_CLUSTER_SUFFIXES,
  buildClusterPreviewText,
  clampInt,
  countAffixSlots,
  defaultJewelOf,
  filterClusterSkills,
  findTierInPool,
  formatSocketOption,
  hasSlotRoom,
  resolveSelectedExtras,
  resolveSelectedNotables,
  socketOptionsFor,
};
export type { SelectedExtraAffix };
