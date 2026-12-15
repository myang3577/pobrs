// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Null mirrors Rust Option<u32> for creating a blank set instead of copying one.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, LoadoutEdit, NamedLoadout, NamedSetSummary } from "../../../backend/types";
import type { JSX } from "react";
import { LoadoutNameDialog } from "./LoadoutNameDialog";
import { useState } from "react";

const NEW_VALUE = "new";

interface CustomLoadoutDialogProps {
  readonly build: BuildView;
  readonly source: NamedLoadout | undefined;
  readonly existingNames: ReadonlySet<string>;
  readonly busy: boolean;
  readonly error: string | undefined;
  readonly onSave: (edit: Extract<LoadoutEdit, { readonly kind: "custom" }>) => Promise<void>;
  readonly onCancel: () => void;
}

function initialChoice(id: number | undefined): string {
  if (id === undefined) {
    return NEW_VALUE;
  }
  return String(id);
}

function parseChoice(value: string): number | null {
  if (value === NEW_VALUE) {
    return null;
  }
  return Number(value);
}

interface SourcePickerProps {
  readonly label: string;
  readonly sets: readonly NamedSetSummary[];
  readonly value: string;
  readonly disabled: boolean;
  readonly onChange: (value: string) => void;
}

function renderSourcePicker({
  label,
  sets,
  value,
  disabled,
  onChange,
}: SourcePickerProps): JSX.Element {
  return (
    <label className="field">
      {label}
      <select
        aria-label={label}
        value={value}
        disabled={disabled}
        onChange={(event) => {
          onChange(event.target.value);
        }}
      >
        <option value={NEW_VALUE}>New</option>
        {sets.map((set) => (
          <option key={set.id} value={String(set.id)}>
            {set.title}
          </option>
        ))}
      </select>
    </label>
  );
}

/**
 * Upstream `Create Custom Loadout` popup (`BuildSetListControl.lua:80-160`).
 * Order of pickers matches upstream: Tree, Skill Set, Item Set, Config Set.
 */
function CustomLoadoutDialog({
  build,
  source,
  existingNames,
  busy,
  error,
  onSave,
  onCancel,
}: CustomLoadoutDialogProps): JSX.Element {
  const [treeSpec, setTreeSpec] = useState(() => initialChoice(source?.tree_spec));
  const [skillSet, setSkillSet] = useState(() => initialChoice(source?.skill_set));
  const [itemSet, setItemSet] = useState(() => initialChoice(source?.item_set));
  const [configSet, setConfigSet] = useState(() => initialChoice(source?.config_set));

  return (
    <LoadoutNameDialog
      title="Create Custom Loadout"
      defaultName={source?.name ?? "New Loadout"}
      existingNames={existingNames}
      busy={busy}
      error={error}
      onCancel={onCancel}
      onSave={async (name) =>
        onSave({
          config_set: parseChoice(configSet),
          item_set: parseChoice(itemSet),
          kind: "custom",
          name,
          skill_set: parseChoice(skillSet),
          tree_spec: parseChoice(treeSpec),
        })
      }
    >
      {renderSourcePicker({
        disabled: busy,
        label: "Copy from Tree:",
        onChange: setTreeSpec,
        sets: build.tree_specs,
        value: treeSpec,
      })}
      {renderSourcePicker({
        disabled: busy,
        label: "Copy from Skill Set:",
        onChange: setSkillSet,
        sets: build.skill_sets,
        value: skillSet,
      })}
      {renderSourcePicker({
        disabled: busy,
        label: "Copy from Item Set:",
        onChange: setItemSet,
        sets: build.item_sets,
        value: itemSet,
      })}
      {renderSourcePicker({
        disabled: busy,
        label: "Copy from Config Set:",
        onChange: setConfigSet,
        sets: build.config_sets,
        value: configSet,
      })}
    </LoadoutNameDialog>
  );
}

export { CustomLoadoutDialog };
