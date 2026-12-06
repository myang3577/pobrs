// Structural diff of two mock builds. It follows the Rust `compare_builds` rules and order.
/* oxlint-disable unicorn/no-null */

// Zero, one, and 1-based positions read clearer as literals; short ternaries keep helpers flat.
/* oxlint-disable eslint/no-magic-numbers, eslint/no-ternary */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  BuildDiff,
  BuildStatDelta,
  BuildView,
  ConfigInputDiff,
  GemDiff,
  GemView,
  MasteryChange,
  SkillGroupDiff,
  TreeSpecDiff,
  WeaponSetDiff,
} from "../../types";
import { diffItems, kindOf, sortedUnion } from "./compare-items";

function nodeChanges(
  base: readonly number[],
  target: readonly number[],
): { readonly added: readonly number[]; readonly removed: readonly number[] } {
  const baseSet = new Set(base);
  const targetSet = new Set(target);
  return {
    added: target.filter((node) => !baseSet.has(node)).toSorted((left, right) => left - right),
    removed: base.filter((node) => !targetSet.has(node)).toSorted((left, right) => left - right),
  };
}

function weaponSetDiffs(base: BuildView, target: BuildView): readonly WeaponSetDiff[] {
  const sets = [
    { base: base.weapon_set1_nodes, set_number: 1, target: target.weapon_set1_nodes },
    { base: base.weapon_set2_nodes, set_number: 2, target: target.weapon_set2_nodes },
  ];
  return sets.flatMap((set) => {
    const { added, removed } = nodeChanges(set.base, set.target);
    if (added.length === 0 && removed.length === 0) {
      return [];
    }
    return [{ added_nodes: added, removed_nodes: removed, set_number: set.set_number }];
  });
}

function masteryPairs(
  from: BuildView["mastery_effects"],
  other: BuildView["mastery_effects"],
): readonly (readonly [number, number])[] {
  return Object.entries(from)
    .filter(([node]) => other[node] === undefined)
    .map(([node, effect]) => [Number(node), effect] as const)
    .toSorted(([left], [right]) => left - right);
}

function changedMasteries(base: BuildView, target: BuildView): readonly MasteryChange[] {
  return Object.entries(base.mastery_effects)
    .flatMap(([node, from]) => {
      const to = target.mastery_effects[node];
      return to === undefined || to === from
        ? []
        : [{ from_effect: from, node_id: Number(node), to_effect: to }];
    })
    .toSorted((left, right) => left.node_id - right.node_id);
}

function diffTree(base: BuildView, target: BuildView): TreeSpecDiff {
  const { added, removed } = nodeChanges(base.allocated_nodes, target.allocated_nodes);
  const targetNodes = new Set(target.allocated_nodes);
  return {
    added_masteries: masteryPairs(target.mastery_effects, base.mastery_effects),
    added_nodes: added,
    ascendancy_changed: base.ascend_class_name !== target.ascend_class_name,
    changed_masteries: changedMasteries(base, target),
    class_changed: base.class_name !== target.class_name,
    removed_masteries: masteryPairs(base.mastery_effects, target.mastery_effects),
    removed_nodes: removed,
    shared_node_count: base.allocated_nodes.filter((node) => targetNodes.has(node)).length,
    weapon_set_diffs: weaponSetDiffs(base, target),
  };
}

function diffGem(name: string, from: GemView | undefined, to: GemView | undefined): GemDiff[] {
  const kind = kindOf(from !== undefined, to !== undefined);
  const same =
    from?.level === to?.level && from?.quality === to?.quality && from?.enabled === to?.enabled;
  if (kind === undefined || same) {
    return [];
  }
  return [
    {
      base_enabled: from?.enabled ?? null,
      base_level: from?.level ?? null,
      base_quality: from?.quality ?? null,
      kind,
      name,
      target_enabled: to?.enabled ?? null,
      target_level: to?.level ?? null,
      target_quality: to?.quality ?? null,
    },
  ];
}

type Group = BuildView["skills"][number];

function diffGems(from: Group | undefined, to: Group | undefined): readonly GemDiff[] {
  const fromGems = new Map(from?.gems.map((gem) => [gem.name_spec, gem]));
  const toGems = new Map(to?.gems.map((gem) => [gem.name_spec, gem]));
  const names = [...new Set([...fromGems.keys(), ...toGems.keys()])];
  return names.flatMap((name) => diffGem(name, fromGems.get(name), toGems.get(name)));
}

function diffGroup(
  index: number,
  from: Group | undefined,
  to: Group | undefined,
): SkillGroupDiff[] {
  const kind = kindOf(from !== undefined, to !== undefined);
  const gemDiffs = diffGems(from, to);
  const sameFlags =
    from?.enabled === to?.enabled && from?.include_in_full_dps === to?.include_in_full_dps;
  if (kind === undefined || (kind === "changed" && sameFlags && gemDiffs.length === 0)) {
    return [];
  }
  const group = from ?? to;
  return [
    {
      base_enabled: from?.enabled ?? null,
      base_full_dps: from?.include_in_full_dps ?? null,
      gem_diffs: gemDiffs,
      index: index + 1,
      kind,
      label: group?.label ?? group?.gems[0]?.name_spec ?? `Group ${index + 1}`,
      target_enabled: to?.enabled ?? null,
      target_full_dps: to?.include_in_full_dps ?? null,
    },
  ];
}

function diffSkills(base: BuildView, target: BuildView): readonly SkillGroupDiff[] {
  const count = Math.max(base.skills.length, target.skills.length);
  return Array.from({ length: count }, (_entry, index) =>
    diffGroup(index, base.skills[index], target.skills[index]),
  ).flat();
}

function configValues(build: BuildView): ReadonlyMap<string, string> {
  return new Map(build.config.map((input) => [input.name, input.value]));
}

function diffValues(
  keys: readonly string[],
  base: ReadonlyMap<string, string>,
  target: ReadonlyMap<string, string>,
): readonly ConfigInputDiff[] {
  return keys.flatMap((key) => {
    const from = base.get(key);
    const to = target.get(key);
    const kind = kindOf(from !== undefined, to !== undefined);
    if (kind === undefined || from === to) {
      return [];
    }
    return [{ base_value: from ?? null, key, kind, target_value: to ?? null }];
  });
}

function choiceValues(build: BuildView): ReadonlyMap<string, string> {
  const choices: [string, string | null][] = [
    ["bandit", build.bandit],
    ["pantheonMajorGod", build.pantheon_major],
    ["pantheonMinorGod", build.pantheon_minor],
  ];
  return new Map(choices.flatMap(([key, value]) => (value === null ? [] : [[key, value]])));
}

function diffConfig(base: BuildView, target: BuildView): readonly ConfigInputDiff[] {
  const baseConfig = configValues(base);
  const targetConfig = configValues(target);
  return [
    ...diffValues(
      ["bandit", "pantheonMajorGod", "pantheonMinorGod"],
      choiceValues(base),
      choiceValues(target),
    ),
    ...diffValues(sortedUnion(baseConfig.keys(), targetConfig.keys()), baseConfig, targetConfig),
  ];
}

function diffStats(base: BuildView, target: BuildView): readonly BuildStatDelta[] {
  return sortedUnion(Object.keys(base.stats), Object.keys(target.stats)).flatMap((key) => {
    const from = base.stats[key] ?? 0;
    const to = target.stats[key] ?? 0;
    const delta = to - from;
    // A `null` stat is not finite. The diff has finite stats only.
    if (base.stats[key] === null || target.stats[key] === null || delta === 0) {
      return [];
    }
    const relative = from > 0 ? delta / from : null;
    return [{ base_value: from, delta, key, relative_delta: relative, target_value: to }];
  });
}

/** Structural and stat differences from `base`, the active build, to `target`. */
function diffBuilds(base: BuildView, target: BuildView): BuildDiff {
  return {
    config: diffConfig(base, target),
    items: diffItems(base, target),
    level_base: base.level,
    level_target: target.level,
    same_game: base.game === target.game,
    skills: diffSkills(base, target),
    stats: diffStats(base, target),
    tree: diffTree(base, target),
    use_second_weapon_set_base: base.use_second_weapon_set,
    use_second_weapon_set_target: target.use_second_weapon_set,
  };
}

export { diffBuilds };
