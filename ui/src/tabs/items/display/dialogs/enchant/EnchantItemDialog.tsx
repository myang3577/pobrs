// Inline handlers are idiomatic React; IPC payloads use null for removal.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop, unicorn/no-null */
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { CardLayout } from "../../../card/CardLayout";
import { EnchantSkillRow } from "./EnchantSkillRow";
import { FilterSelect } from "../../../uniques/FilterSelect";
import type { JSX } from "react";
import { MOD_SORT_OPTIONS } from "../../../uniques/sort-stats";
import { ModDialogFooter } from "../ModDialogFooter";
import { Modal } from "../../../../../header/modals/Modal";
import { useEnchantDialogState } from "./use-enchant-dialog";
import { useTextComparisons } from "../../../card/computed/use-item-comparisons";

const NONE = 0;
const SINGLE = 1;

interface EnchantItemDialogProps {
  readonly itemId: number;
  readonly slot: number;
  readonly disabled: boolean;
  readonly onApply: (line: string | null) => Promise<boolean>;
  readonly onClose: () => void;
}

/**
 * Upstream "Enchant Item" dialog (`ItemsTab.lua:2919-3133`): Skill + All skills (helmets),
 * Source, Sort by, Enchantment, and Enchant / Remove / Cancel.
 */
function EnchantItemDialog({
  itemId,
  slot,
  disabled,
  onApply,
  onClose,
}: EnchantItemDialogProps): JSX.Element {
  const state = useEnchantDialogState(itemId, slot);
  const previewDiffs = useTextComparisons(state.previewRaw);

  async function submit(line: string | null): Promise<void> {
    if (await onApply(line)) {
      onClose();
    }
  }

  return (
    <Modal title="Enchant Item" onClose={onClose}>
      {state.hasSkills && (
        <EnchantSkillRow
          activeSkill={state.activeSkill}
          effectiveAllSkills={state.effectiveAllSkills}
          hasUsedSkills={state.hasUsedSkills}
          skills={state.skills}
          onSelectSkill={state.handleSelectSkill}
          onToggleAll={state.handleToggleAllSkills}
        />
      )}
      <div className="craft-row">
        <label className="item-control-row">
          <span>Source:</span>
          <select
            value={state.activeSource?.source_id ?? ""}
            disabled={state.sources.length <= SINGLE}
            onChange={(event) => {
              state.handleSelectSource(event.target.value);
            }}
          >
            {state.sources.map((entry) => (
              <option key={entry.source_id} value={entry.source_id}>
                {entry.label}
              </option>
            ))}
          </select>
        </label>
        <div className="item-control-row">
          <span>Sort by:</span>
          <FilterSelect
            label="Sort by"
            options={MOD_SORT_OPTIONS.poe1}
            value={state.sortStat}
            onChange={state.handleSortStatChange}
          />
        </div>
      </div>
      <CardLayout raw={state.previewRaw} diffs={previewDiffs}>
        <label className="item-control-row">
          <span>Enchantment:</span>
          <select
            value={state.selectedLine}
            disabled={state.sortedLines.length === NONE}
            onChange={(event) => {
              state.handleSelectLine(event.target.value);
            }}
          >
            {state.sortedLines.map((line) => (
              <option key={line} value={line}>
                {line}
              </option>
            ))}
          </select>
        </label>
      </CardLayout>
      <ModDialogFooter
        error={state.error}
        primaryLabel="Enchant"
        primaryDisabled={disabled || state.selectedLine === ""}
        onSubmit={async () => submit(state.selectedLine)}
        secondaryLabel="Remove"
        secondaryDisabled={disabled}
        onSecondary={async () => submit(null)}
        onClose={onClose}
      />
    </Modal>
  );
}

export { EnchantItemDialog };
