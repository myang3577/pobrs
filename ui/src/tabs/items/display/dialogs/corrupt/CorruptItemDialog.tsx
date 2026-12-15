// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { CorruptItemRequest, Game } from "../../../../../backend/types";
import { CardLayout } from "../../../card/CardLayout";
import { CorruptImplicitsPanel } from "./CorruptImplicitsPanel";
import { CorruptModeTabs } from "./CorruptModeTabs";
import { CorruptRollRanges } from "./CorruptRollRanges";
import type { JSX } from "react";
import { ModDialogFooter } from "../ModDialogFooter";
import { Modal } from "../../../../../header/modals/Modal";
import { useCorruptDialogState } from "./use-corrupt-dialog";
import { useTextComparisons } from "../../../card/computed/use-item-comparisons";

interface CorruptItemDialogProps {
  readonly game: Game;
  readonly itemId: number;
  readonly disabled: boolean;
  readonly onApply: (request: CorruptItemRequest) => Promise<boolean>;
  readonly onClose: () => void;
}

interface DialogLabels {
  readonly primaryTab: string;
  readonly save: string;
  readonly title: string;
}

function labelsForGame(game: Game): DialogLabels {
  if (game === "poe2") {
    return { primaryTab: "Enchants", save: "Corrupted", title: "Corrupted Item" };
  }
  return { primaryTab: "Implicits", save: "Corrupt", title: "Corrupt Item" };
}

/**
 * Upstream "Corrupt Item" (`PoE` 1) and "Corrupted Item" (`PoE` 2) dialog
 * (`PoE 1 ItemsTab.lua:3293-3686`, `PoE 2 ItemsTab.lua:3078-3377`).
 */
function CorruptItemDialog({
  game,
  itemId,
  disabled,
  onApply,
  onClose,
}: CorruptItemDialogProps): JSX.Element {
  const state = useCorruptDialogState(itemId);
  const previewDiffs = useTextComparisons(state.previewRaw);
  const labels = labelsForGame(game);

  async function handleSubmit(): Promise<void> {
    if (state.request !== undefined && (await onApply(state.request))) {
      onClose();
    }
  }

  return (
    <Modal title={labels.title} onClose={onClose}>
      {state.canRollRanges && (
        <CorruptModeTabs
          mode={state.mode}
          primaryTabLabel={labels.primaryTab}
          onSelect={state.handleModeChange}
        />
      )}
      <CardLayout raw={state.previewRaw} diffs={previewDiffs}>
        {state.mode === "implicits" && (
          <CorruptImplicitsPanel
            game={game}
            itemId={itemId}
            sources={state.sources}
            activeSource={state.activeSource}
            selections={state.selections}
            onSelectSource={state.handleSelectSource}
            onSelectSlot={state.handleSelectSlot}
          />
        )}
        {state.mode === "roll_ranges" && (
          <CorruptRollRanges
            lines={state.rollLines}
            values={state.rollValues}
            onChange={state.handleRollValueChange}
          />
        )}
      </CardLayout>
      <ModDialogFooter
        error={state.error}
        primaryLabel={labels.save}
        primaryDisabled={disabled || state.request === undefined}
        onSubmit={handleSubmit}
        onClose={onClose}
      />
    </Modal>
  );
}

export { CorruptItemDialog };
