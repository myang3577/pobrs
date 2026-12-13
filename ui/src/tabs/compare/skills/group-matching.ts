// The pairs of socket groups and their aligned gem lists, as upstream `CompareTab:DrawSkills`
// Matches them: the most similar groups first, by the share of gem names that they have in common.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Zero, as no shared names, reads clearer as a literal. A short ternary adds the missing gems.
/* oxlint-disable eslint/no-magic-numbers, eslint/no-ternary */

import type { GemView, SkillGroupView } from "../../../backend/types";

/** A gem in an aligned list: in both groups, in this group only, or in the other group only. */
interface GemEntry {
  readonly name: string;
  readonly status: "additional" | "common" | "missing";
  /** `undefined` for a missing gem and for an imbued support. */
  readonly gem: GemView | undefined;
}

/** A group of each build, or of one build only, with the gems aligned. */
interface GroupPair {
  readonly key: string;
  /** 0-based position of the group of the active build. */
  readonly primaryIndex: number | undefined;
  readonly comparedIndex: number | undefined;
  readonly primaryGems: readonly GemEntry[];
  readonly comparedGems: readonly GemEntry[];
}

type IndexPair = readonly [number | undefined, number | undefined];

interface ListedGem {
  readonly name: string;
  readonly gem: GemView | undefined;
}

/** The gems of a group, with its imbued support last (`getGemsWithImbued`). */
function listedGems(group: SkillGroupView | undefined): readonly ListedGem[] {
  if (group === undefined) {
    return [];
  }
  const gems: ListedGem[] = group.gems.map((gem) => ({ gem, name: gem.name_spec }));
  if (group.imbued_support !== null) {
    gems.push({ gem: undefined, name: group.imbued_support });
  }
  return gems;
}

function nameSet(group: SkillGroupView): ReadonlySet<string> {
  return new Set(listedGems(group).map((gem) => gem.name));
}

/** Shared names divided by all names (`groupSimilarity`). */
function similarity(left: ReadonlySet<string>, right: ReadonlySet<string>): number {
  const all = new Set([...left, ...right]);
  if (all.size === 0) {
    return 0;
  }
  const shared = [...all].filter((name) => left.has(name) && right.has(name)).length;
  return shared / all.size;
}

/** The pairs that share a gem, the most similar first. */
function scoredPairs(
  primary: readonly SkillGroupView[],
  compared: readonly SkillGroupView[],
): readonly { readonly own: number; readonly other: number }[] {
  const otherSets = compared.map((group) => nameSet(group));
  return primary
    .flatMap((group, own) => {
      const names = nameSet(group);
      return otherSets.map((other, index) => ({
        other: index,
        own,
        score: similarity(names, other),
      }));
    })
    .filter((scored) => scored.score > 0)
    .toSorted((left, right) => right.score - left.score);
}

/** The positions below `count` that `matched` lacks. */
function unmatched(count: number, matched: ReadonlySet<number>): number[] {
  return Array.from({ length: count }, (_unused, index) => index).filter(
    (index) => !matched.has(index),
  );
}

/** Greedy matching: the best pairs first, each group in one pair at most. */
function bestPairs(
  primary: readonly SkillGroupView[],
  compared: readonly SkillGroupView[],
): readonly (readonly [number, number])[] {
  const ownMatched = new Set<number>();
  const otherMatched = new Set<number>();
  const pairs: (readonly [number, number])[] = [];
  for (const { own, other } of scoredPairs(primary, compared)) {
    if (!ownMatched.has(own) && !otherMatched.has(other)) {
      pairs.push([own, other]);
      ownMatched.add(own);
      otherMatched.add(other);
    }
  }
  return pairs;
}

/** Matched pairs, then the groups of the active build, then the compared groups, alone. */
function matchGroups(
  primary: readonly SkillGroupView[],
  compared: readonly SkillGroupView[],
): readonly IndexPair[] {
  const pairs = bestPairs(primary, compared);
  const ownMatched = new Set(pairs.map(([own]) => own));
  const otherMatched = new Set(pairs.map(([, other]) => other));
  return [
    ...pairs,
    ...unmatched(primary.length, ownMatched).map((own): IndexPair => [own, undefined]),
    ...unmatched(compared.length, otherMatched).map((other): IndexPair => [undefined, other]),
  ];
}

function gemEntry(
  listed: ListedGem | undefined,
  name: string,
  status: GemEntry["status"],
): GemEntry {
  return { gem: listed?.gem, name, status };
}

/** The gems of `gems` that `names` lacks. */
function onlyIn(gems: readonly ListedGem[], names: ReadonlySet<string>): GemEntry[] {
  return gems
    .filter((gem) => !names.has(gem.name))
    .map((gem) => gemEntry(gem, gem.name, "additional"));
}

/** The names of `from` that `names` lacks, sorted, as missing entries. */
function missingIn(names: ReadonlySet<string>, from: ReadonlySet<string>): GemEntry[] {
  return [...from]
    .filter((name) => !names.has(name))
    .toSorted()
    .map((name) => gemEntry(undefined, name, "missing"));
}

/** The gems of `gems` with a name of `names`, in the order of `names`. */
function commonIn(gems: readonly ListedGem[], names: readonly string[]): GemEntry[] {
  return names.map((name) =>
    gemEntry(
      gems.find((gem) => gem.name === name),
      name,
      "common",
    ),
  );
}

/** Common gems in the order of the active build, the gems of each side, then the missing ones. */
function alignGems(
  own: SkillGroupView | undefined,
  other: SkillGroupView | undefined,
): readonly [GemEntry[], GemEntry[]] {
  const ownGems = listedGems(own);
  const otherGems = listedGems(other);
  const ownNames = new Set(ownGems.map((gem) => gem.name));
  const otherNames = new Set(otherGems.map((gem) => gem.name));
  const commonNames = [...ownNames].filter((name) => otherNames.has(name));
  const both = own !== undefined && other !== undefined;
  return [
    [
      ...commonIn(ownGems, commonNames),
      ...onlyIn(ownGems, otherNames),
      ...(both ? missingIn(ownNames, otherNames) : []),
    ],
    [
      ...commonIn(otherGems, commonNames),
      ...onlyIn(otherGems, ownNames),
      ...(both ? missingIn(otherNames, ownNames) : []),
    ],
  ];
}

function groupAt(
  groups: readonly SkillGroupView[],
  index: number | undefined,
): SkillGroupView | undefined {
  if (index === undefined) {
    return undefined;
  }
  return groups[index];
}

/** The pairs of groups that the Skills view shows, in order. */
function groupPairs(
  primary: readonly SkillGroupView[],
  compared: readonly SkillGroupView[],
): readonly GroupPair[] {
  return matchGroups(primary, compared).map(([own, other]) => {
    const [primaryGems, comparedGems] = alignGems(groupAt(primary, own), groupAt(compared, other));
    return {
      comparedGems,
      comparedIndex: other,
      key: `${own ?? "-"}:${other ?? "-"}`,
      primaryGems,
      primaryIndex: own,
    };
  });
}

export { groupPairs };
export type { GemEntry, GroupPair };
