// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Tauri IPC takes JSON null for "keep the current set".
/* oxlint-disable unicorn/no-null */

// The options of each set list are new on each render, as the sets of the build change.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop */

import type { BuildView, LoadoutSelection, NamedSetSummary } from "../../../backend/types";
import { HeaderSelect } from "../../../header/HeaderSelect";
import type { JSX } from "react";

type SetField = keyof LoadoutSelection;

const SETS: readonly {
  readonly field: SetField;
  readonly label: string;
  readonly sets: (build: BuildView) => readonly NamedSetSummary[];
  readonly active: (build: BuildView) => number;
}[] = [
  {
    active: (build) => build.active_spec,
    field: "tree_spec",
    label: "Tree set",
    sets: (build) => build.tree_specs,
  },
  {
    active: (build) => build.active_skill_set,
    field: "skill_set",
    label: "Skill set",
    sets: (build) => build.skill_sets,
  },
  {
    active: (build) => build.active_item_set,
    field: "item_set",
    label: "Item set",
    sets: (build) => build.item_sets,
  },
  {
    active: (build) => build.active_config_set,
    field: "config_set",
    label: "Config set",
    sets: (build) => build.config_sets,
  },
];

const KEEP: LoadoutSelection = {
  config_set: null,
  item_set: null,
  skill_set: null,
  tree_spec: null,
};

interface CompareSetBarProps {
  readonly build: BuildView;
  /** Selects one set of the compared build. */
  readonly onSelect: (selection: LoadoutSelection) => void;
}

/** The tree, skill, item, and config set of the compared build, as upstream's set row. */
function CompareSetBar({ build, onSelect }: CompareSetBarProps): JSX.Element {
  return (
    <div className="compare-bar" role="group" aria-label="Compared build sets">
      {SETS.map(({ active, field, label, sets }) => (
        <HeaderSelect
          key={field}
          label={`${label}:`}
          ariaLabel={`Compared ${label.toLowerCase()}`}
          value={String(active(build))}
          options={sets(build).map((set) => ({ label: set.title, value: String(set.id) }))}
          onChange={(value) => {
            onSelect({ ...KEEP, [field]: Number(value) });
          }}
        />
      ))}
    </div>
  );
}

export { CompareSetBar };
