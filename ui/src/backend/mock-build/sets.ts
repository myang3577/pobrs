// Fixtures mirror the JSON that the Rust commands return.
/* oxlint-disable eslint/sort-keys */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { BuildView, NamedSetSummary } from "../types";

type SetFields = Pick<
  BuildView,
  | "active_config_set"
  | "active_item_set"
  | "active_skill_set"
  | "active_spec"
  | "config_sets"
  | "item_sets"
  | "skill_sets"
  | "tree_specs"
  | "use_second_weapon_set"
>;

const DEFAULT_SET: readonly NamedSetSummary[] = [{ id: 1, title: "Default" }];

/** The sets of a new build: one of each kind. */
const BLANK_SETS: SetFields = {
  tree_specs: DEFAULT_SET,
  active_spec: 1,
  item_sets: DEFAULT_SET,
  active_item_set: 1,
  use_second_weapon_set: false,
  skill_sets: DEFAULT_SET,
  active_skill_set: 1,
  config_sets: DEFAULT_SET,
  active_config_set: 1,
};

/** The sets of the demo build: two of each kind. */
const DEMO_SETS: SetFields = {
  ...BLANK_SETS,
  tree_specs: [...DEFAULT_SET, { id: 2, title: "Tree 2" }],
  item_sets: [...DEFAULT_SET, { id: 2, title: "Set 2" }],
  skill_sets: [...DEFAULT_SET, { id: 2, title: "Set 2" }],
  config_sets: [...DEFAULT_SET, { id: 2, title: "Set 2" }],
};

function requireSet(kind: string, sets: readonly NamedSetSummary[], id: number): void {
  if (!sets.some((set) => set.id === id)) {
    throw new Error(`${kind} ${id} not found in the active build`);
  }
}

function setActiveSpec(build: BuildView, specIndex: number): BuildView {
  requireSet("tree spec", build.tree_specs, specIndex);
  return { ...build, active_spec: specIndex };
}

function setActiveItemSet(build: BuildView, setId: number): BuildView {
  requireSet("item set", build.item_sets, setId);
  return { ...build, active_item_set: setId, use_second_weapon_set: false };
}

function setWeaponSwap(build: BuildView, useSecondWeaponSet: boolean): BuildView {
  return { ...build, use_second_weapon_set: useSecondWeaponSet };
}

function setActiveSkillSet(build: BuildView, setId: number): BuildView {
  requireSet("skill set", build.skill_sets, setId);
  return { ...build, active_skill_set: setId };
}

function setActiveConfigSet(build: BuildView, setId: number): BuildView {
  requireSet("config set", build.config_sets, setId);
  return { ...build, active_config_set: setId };
}

export {
  BLANK_SETS,
  DEMO_SETS,
  setActiveConfigSet,
  setActiveItemSet,
  setActiveSkillSet,
  setActiveSpec,
  setWeaponSwap,
};
