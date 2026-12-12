// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { BuildPlanner } from "./use-build-planner";
import type { BuildView } from "../../../backend/types";
import type { JSX } from "react";
import { SetSelect } from "./SetSelect";

interface PlannerSetsProps {
  readonly build: BuildView;
  readonly planner: BuildPlanner;
}

/** The tree, skill, and item set of the file. */
function PlannerSets({ build, planner }: PlannerSetsProps): JSX.Element {
  const { form, update } = planner;
  return (
    <div className="import-actions">
      <SetSelect
        label="Tree"
        title="Which passive tree to export"
        sets={build.tree_specs}
        value={form.sets.tree_spec}
        onChange={(id) => {
          update({ sets: { ...form.sets, tree_spec: id } });
        }}
      />
      <SetSelect
        label="Skill"
        title="Which skill set to export"
        sets={build.skill_sets}
        value={form.sets.skill_set}
        onChange={(id) => {
          update({ sets: { ...form.sets, skill_set: id } });
        }}
      />
      <SetSelect
        label="Item"
        title="Which item set to export"
        sets={build.item_sets}
        value={form.sets.item_set}
        onChange={(id) => {
          update({ sets: { ...form.sets, item_set: id } });
        }}
      />
    </div>
  );
}

export { PlannerSets };
