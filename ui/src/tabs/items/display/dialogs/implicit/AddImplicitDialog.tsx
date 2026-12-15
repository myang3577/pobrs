// Inline handlers are idiomatic React; DOM events are mutable browser objects.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { AddImplicitRequest } from "../../../../../backend/types";
import { CardLayout } from "../../../card/CardLayout";
import { FilterSelect } from "../../../uniques/FilterSelect";
import { ImplicitPickerFields } from "./ImplicitPickerFields";
import type { JSX } from "react";
import { MOD_SORT_OPTIONS } from "../../../uniques/sort-stats";
import { ModDialogFooter } from "../ModDialogFooter";
import { Modal } from "../../../../../header/modals/Modal";
import { useImplicitDialogState } from "./use-implicit-dialog";
import { useTextComparisons } from "../../../card/computed/use-item-comparisons";

const SINGLE = 1;

interface AddImplicitDialogProps {
  readonly itemId: number;
  readonly disabled: boolean;
  readonly onApply: (request: AddImplicitRequest) => Promise<boolean>;
  readonly onClose: () => void;
}

/**
 * Upstream PoE 1 "Add Implicit to Item" dialog (`Modules/AddImplicitPopup.lua`):
 * Source (Vestigial, Searing Exarch, Eater of Worlds, Custom), Sort by, Type / Modifier,
 * and Add / Cancel.
 */
function AddImplicitDialog({
  itemId,
  disabled,
  onApply,
  onClose,
}: AddImplicitDialogProps): JSX.Element {
  const state = useImplicitDialogState(itemId);
  const previewDiffs = useTextComparisons(state.previewRaw);
  const isCustom = state.activeSource?.id === "custom";
  const isVestigial = state.activeSource?.id === "vestigial";

  async function handleSubmit(): Promise<void> {
    if (state.request !== undefined && (await onApply(state.request))) {
      onClose();
    }
  }

  return (
    <Modal title="Add Implicit to Item" onClose={onClose}>
      <div className="craft-row">
        <label className="item-control-row">
          <span>Source:</span>
          <select
            value={state.activeSource?.id ?? ""}
            disabled={state.sources.length <= SINGLE}
            onChange={(event) => {
              const next = state.sources.find((entry) => entry.id === event.target.value);
              if (next !== undefined) {
                state.handleSelectSource(next.id);
              }
            }}
          >
            {state.sources.map((entry) => (
              <option key={entry.id} value={entry.id}>
                {entry.label}
              </option>
            ))}
          </select>
        </label>
        {!isCustom && (
          <div className="item-control-row">
            <span>Sort by:</span>
            <FilterSelect
              label="Sort by"
              options={MOD_SORT_OPTIONS.poe1}
              value={state.sortStat}
              onChange={state.handleSortStatChange}
            />
          </div>
        )}
      </div>
      {isCustom && (
        <label className="item-control-row">
          <span>Modifier:</span>
          <input
            type="text"
            value={state.customText}
            onChange={(event) => {
              state.handleCustomTextChange(event.target.value);
            }}
          />
        </label>
      )}
      {!isCustom && (
        <CardLayout raw={state.previewRaw} diffs={previewDiffs}>
          <ImplicitPickerFields
            activeGroup={state.activeGroup}
            groupMods={state.groupMods}
            isVestigial={isVestigial}
            selectedMod={state.selectedMod}
            sortedGroups={state.sortedGroups}
            onSelectGroup={state.handleSelectGroup}
            onSelectMod={state.handleSelectMod}
          />
        </CardLayout>
      )}
      <ModDialogFooter
        error={state.error}
        primaryLabel="Add"
        primaryDisabled={disabled || state.request === undefined}
        onSubmit={handleSubmit}
        onClose={onClose}
      />
    </Modal>
  );
}

export { AddImplicitDialog };
