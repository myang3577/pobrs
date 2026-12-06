// Structural diff of two mock builds or tree specs. Follows the Rust `compare` rules and order.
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
  MasteryChange,
  TreeSpecDiff,
  WeaponSetDiff,
} from "../../types";
import { diffItems, kindOf, sortedUnion } from "./compare-items";
import { getSetSnapshots, readSnapshot } from "./snapshots";
import { diffSkills } from "./compare-skills";

interface TreeState {
  readonly allocated: readonly number[];
  readonly masteries: BuildView["mastery_effects"];
  readonly weaponSet1: readonly number[];
  readonly weaponSet2: readonly number[];
  readonly className: string | null;
  readonly ascendClassName: string | null;
}

function nodeChanges(
  base: readonly number[],
  target: readonly number[],
): {
  readonly added: readonly number[];
  readonly removed: readonly number[];
  readonly shared: number;
} {
  const baseSet = new Set(base);
  const targetSet = new Set(target);
  return {
    added: [...targetSet]
      .filter((node) => !baseSet.has(node))
      .toSorted((left, right) => left - right),
    removed: [...baseSet]
      .filter((node) => !targetSet.has(node))
      .toSorted((left, right) => left - right),
    shared: [...baseSet].filter((node) => targetSet.has(node)).length,
  };
}

function weaponSetDiffs(base: TreeState, target: TreeState): readonly WeaponSetDiff[] {
  const sets = [
    { base: base.weaponSet1, set_number: 1, target: target.weaponSet1 },
    { base: base.weaponSet2, set_number: 2, target: target.weaponSet2 },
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

function changedMasteries(
  base: BuildView["mastery_effects"],
  target: BuildView["mastery_effects"],
): readonly MasteryChange[] {
  return Object.entries(base)
    .flatMap(([node, from]) => {
      const to = target[node];
      return to === undefined || to === from
        ? []
        : [{ from_effect: from, node_id: Number(node), to_effect: to }];
    })
    .toSorted((left, right) => left.node_id - right.node_id);
}

function activeTreeState(build: BuildView): TreeState {
  return {
    allocated: build.allocated_nodes,
    ascendClassName: build.ascend_class_name,
    className: build.class_name,
    masteries: build.mastery_effects,
    weaponSet1: build.weapon_set1_nodes,
    weaponSet2: build.weapon_set2_nodes,
  };
}

function specStateOf(build: BuildView, specIndex: number): TreeState {
  if (!build.tree_specs.some((spec) => spec.id === specIndex)) {
    throw new Error(`tree spec ${specIndex} not found`);
  }
  if (specIndex === build.active_spec) {
    return activeTreeState(build);
  }
  const snap = readSnapshot(getSetSnapshots(build), "tree_spec", specIndex);
  if (snap.kind !== "tree_spec") {
    throw new Error(`tree spec ${specIndex} not found`);
  }
  return {
    allocated: snap.data.allocated_nodes,
    ascendClassName: build.ascend_class_name,
    className: build.class_name,
    masteries: snap.data.mastery_effects,
    weaponSet1: snap.data.weapon_set1_nodes,
    weaponSet2: snap.data.weapon_set2_nodes,
  };
}

function diffTreeState(base: TreeState, target: TreeState): TreeSpecDiff {
  const { added, removed, shared } = nodeChanges(base.allocated, target.allocated);
  return {
    added_masteries: masteryPairs(target.masteries, base.masteries),
    added_nodes: added,
    ascendancy_changed: base.ascendClassName !== target.ascendClassName,
    changed_masteries: changedMasteries(base.masteries, target.masteries),
    class_changed: base.className !== target.className,
    removed_masteries: masteryPairs(base.masteries, target.masteries),
    removed_nodes: removed,
    shared_node_count: shared,
    weapon_set_diffs: weaponSetDiffs(base, target),
  };
}

/** Deterministic mock tree spec comparison mirroring `AppState::compare_tree_specs`. */
function mockCompareTreeSpecs(
  build: BuildView,
  baseSpecIndex: number,
  targetSpecIndex: number,
): TreeSpecDiff {
  return diffTreeState(specStateOf(build, baseSpecIndex), specStateOf(build, targetSpecIndex));
}

const CUSTOM_MODS_KEY = "customMods";
const CHARACTER_CHOICE_KEYS: ReadonlySet<string> = new Set([
  "bandit",
  "pantheonMajorGod",
  "pantheonMinorGod",
]);
const CHARACTER_CHOICE_ORDER: readonly string[] = [
  "className",
  "ascendClassName",
  "bandit",
  "pantheonMajorGod",
  "pantheonMinorGod",
];

function effectiveCustomMods(build: BuildView): string | undefined {
  const blocks = build.custom_mod_blocks;
  const singleEmpty = blocks.length === 1 && blocks[0]?.text === "";
  if (blocks.length === 0 || singleEmpty) {
    const legacy = build.config.find(
      (input) => input.kind === "text" && input.name === CUSTOM_MODS_KEY,
    )?.value;
    if (legacy !== undefined && legacy !== "") {
      return legacy;
    }
    return undefined;
  }
  const joined = blocks
    .filter((block) => block.enabled && block.text !== "")
    .map((block) => block.text)
    .join("\n");
  return joined === "" ? undefined : joined;
}

function configValues(build: BuildView): ReadonlyMap<string, string> {
  const values = new Map<string, string>();
  for (const input of build.config) {
    if (!CHARACTER_CHOICE_KEYS.has(input.name) && input.name !== CUSTOM_MODS_KEY) {
      values.set(input.name, input.value);
    }
  }
  const mods = effectiveCustomMods(build);
  if (mods !== undefined) {
    values.set(CUSTOM_MODS_KEY, mods);
  }
  return values;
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

function resolveChoice(
  build: BuildView,
  key: string,
  metaValue: string | null,
): string | undefined {
  const configText = build.config.findLast(
    (input) => input.kind === "text" && input.name === key,
  )?.value;
  const trimmed = (configText ?? metaValue)?.trim();
  if (trimmed === undefined || trimmed === "" || trimmed === "None") {
    return undefined;
  }
  return trimmed;
}

function choiceValues(build: BuildView): ReadonlyMap<string, string> {
  const choices: [string, string | undefined][] = [
    ["className", build.class_name ?? undefined],
    ["ascendClassName", build.ascend_class_name ?? undefined],
    ["bandit", resolveChoice(build, "bandit", build.bandit)],
    ["pantheonMajorGod", resolveChoice(build, "pantheonMajorGod", build.pantheon_major)],
    ["pantheonMinorGod", resolveChoice(build, "pantheonMinorGod", build.pantheon_minor)],
  ];
  return new Map(choices.flatMap(([key, value]) => (value === undefined ? [] : [[key, value]])));
}

function diffConfig(base: BuildView, target: BuildView): readonly ConfigInputDiff[] {
  const baseConfig = configValues(base);
  const targetConfig = configValues(target);
  return [
    ...diffValues(CHARACTER_CHOICE_ORDER, choiceValues(base), choiceValues(target)),
    ...diffValues(sortedUnion(baseConfig.keys(), targetConfig.keys()), baseConfig, targetConfig),
  ];
}

function normalizeZero(value: number): number {
  return value + 0;
}

function statDeltaEntry(
  key: string,
  rawBase: number | null | undefined,
  rawTarget: number | null | undefined,
): readonly BuildStatDelta[] {
  // A `null` stat is not finite. The diff has finite stats only.
  if (rawBase === null || rawTarget === null) {
    return [];
  }
  const from = rawBase ?? 0;
  const to = rawTarget ?? 0;
  const delta = normalizeZero(to - from);
  if (!Number.isFinite(from) || !Number.isFinite(to) || delta === 0 || !Number.isFinite(delta)) {
    return [];
  }
  const ratio = delta / from;
  const relative = from > 0 && Number.isFinite(ratio) ? normalizeZero(ratio) : null;
  return [
    {
      base_value: normalizeZero(from),
      delta,
      key,
      relative_delta: relative,
      target_value: normalizeZero(to),
    },
  ];
}

function diffStats(base: BuildView, target: BuildView): readonly BuildStatDelta[] {
  return sortedUnion(Object.keys(base.stats), Object.keys(target.stats)).flatMap((key) =>
    statDeltaEntry(key, base.stats[key], target.stats[key]),
  );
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
    tree: diffTreeState(activeTreeState(base), activeTreeState(target)),
    use_second_weapon_set_base: base.use_second_weapon_set,
    use_second_weapon_set_target: target.use_second_weapon_set,
  };
}

export { diffBuilds, mockCompareTreeSpecs };
