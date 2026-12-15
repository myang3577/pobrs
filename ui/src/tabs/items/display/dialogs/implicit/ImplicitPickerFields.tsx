// Inline handlers are idiomatic React; DOM events are mutable browser objects.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ImplicitGroupOption, ImplicitModOption } from "../../../../../backend/types";
import type { JSX } from "react";
import { implicitGroupKey } from "./use-implicit-dialog";

const NONE = 0;

interface ImplicitPickerFieldsProps {
  readonly activeGroup: ImplicitGroupOption | undefined;
  readonly groupMods: readonly ImplicitModOption[];
  readonly isVestigial: boolean;
  readonly selectedMod: ImplicitModOption | undefined;
  readonly sortedGroups: readonly ImplicitGroupOption[];
  readonly onSelectGroup: (groupKey: string) => void;
  readonly onSelectMod: (modId: string) => void;
}

/** Type and Modifier drop-downs (plus Vestigial source note) for Add Implicit. */
function ImplicitPickerFields({
  activeGroup,
  groupMods,
  isVestigial,
  selectedMod,
  sortedGroups,
  onSelectGroup,
  onSelectMod,
}: ImplicitPickerFieldsProps): JSX.Element {
  let primaryLabel = "Type:";
  if (isVestigial) {
    primaryLabel = "Modifier:";
  }
  let groupValue = "";
  if (activeGroup !== undefined) {
    groupValue = implicitGroupKey(activeGroup);
  }
  return (
    <>
      <label className="item-control-row">
        <span>{primaryLabel}</span>
        <select
          value={groupValue}
          disabled={sortedGroups.length === NONE}
          onChange={(event) => {
            onSelectGroup(event.target.value);
          }}
        >
          {sortedGroups.map((group) => (
            <option key={implicitGroupKey(group)} value={implicitGroupKey(group)}>
              {group.label}
            </option>
          ))}
        </select>
      </label>
      {!isVestigial && (
        <label className="item-control-row">
          <span>Modifier:</span>
          <select
            value={selectedMod?.id ?? ""}
            disabled={groupMods.length === NONE}
            onChange={(event) => {
              onSelectMod(event.target.value);
            }}
          >
            {groupMods.map((mod) => (
              <option key={mod.id} value={mod.id}>
                {mod.label}
              </option>
            ))}
          </select>
        </label>
      )}
      {isVestigial &&
        selectedMod?.unique_title !== undefined &&
        selectedMod.unique_title !== null && (
          <p className="muted">Source: {selectedMod.unique_title}</p>
        )}
    </>
  );
}

export { ImplicitPickerFields };
