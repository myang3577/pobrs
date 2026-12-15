// The affix drop-downs of a crafted item (upstream `ItemsTabClass:UpdateAffixControl`): their
// Entries, labels, and the tier and roll of the "Roll:" slider.

import type { AffixGroupOption, AffixSource, AffixType } from "../../../../../backend/types";

/** The affix pools that an item rolls from, without a special craft. */
const BASE_POOLS: ReadonlySet<AffixSource> = new Set([
  "abyss_jewel",
  "charm",
  "cluster_jewel",
  "explicit",
  "flask",
  "graft",
  "jewel",
  "prosperos_coin",
  "tincture",
]);

const RANGE = /\(-?[\d.]+--?[\d.]+\)/gu;
const NUMBER = /-?\d+\.?\d*/gu;
/** Upstream keeps a roll of 0 off the boundary, which would read as the tier below. */
const LOWEST_ROLL = 1e-4;
const FIRST = 0;
const ONE = 1;

/** The groups of `groups` that a slot of `affixType` offers: the affix pools of the item. */
function slotGroups(
  groups: readonly AffixGroupOption[],
  affixType: AffixType,
): readonly AffixGroupOption[] {
  return groups.filter((group) => group.affix_type === affixType && BASE_POOLS.has(group.source));
}

function groupKey(group: AffixGroupOption): string {
  return `${group.source}:${group.group}`;
}

/** The group of tier `tierId`. */
function groupOfTier(
  groups: readonly AffixGroupOption[],
  tierId: string,
): AffixGroupOption | undefined {
  return groups.find((group) => group.tiers.some((tier) => tier.id === tierId));
}

/** The tier IDs of `group` from the lowest level, as upstream orders them. */
function tierIds(group: AffixGroupOption): readonly string[] {
  return group.tiers.map((tier) => tier.id).toReversed();
}

/** The entry of the drop-down: the lines, with `#` for each value when the group has tiers. */
function groupLabel(group: AffixGroupOption): string {
  const lines = (group.tiers[FIRST]?.lines ?? []).join("/");
  if (group.tiers.length <= ONE) {
    return lines;
  }
  return lines.replaceAll(RANGE, "#").replaceAll(NUMBER, "#");
}

/** Whether the "Roll:" slider shows: the group has tiers or a value range. */
function hasRoll(group: AffixGroupOption): boolean {
  return (
    group.tiers.length > ONE ||
    group.tiers.some((tier) => tier.lines.some((line) => new RegExp(RANGE.source, "u").test(line)))
  );
}

/** The slider position, from 0 to 1, of tier `tierId` with roll `range`. */
function rollPosition(group: AffixGroupOption, tierId: string, range: number): number {
  const ids = tierIds(group);
  const index = Math.max(FIRST, ids.indexOf(tierId));
  if (range === FIRST && index > FIRST) {
    return (index + LOWEST_ROLL) / ids.length;
  }
  return (index + range) / ids.length;
}

/** The tier and the roll at slider position `position` (upstream `SliderControl:GetDivVal`). */
function tierAtRoll(
  group: AffixGroupOption,
  position: number,
): { readonly tierId: string; readonly range: number } {
  const ids = tierIds(group);
  const scaled = position * ids.length;
  const index = Math.max(ONE, Math.ceil(scaled));
  return { range: scaled - index + ONE, tierId: ids[index - ONE] ?? "" };
}

export {
  BASE_POOLS,
  groupKey,
  groupLabel,
  groupOfTier,
  hasRoll,
  rollPosition,
  slotGroups,
  tierAtRoll,
};
