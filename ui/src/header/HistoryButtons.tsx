// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { BuildEdits } from "../state/edits/use-build-edits";
import type { BuildView } from "../backend/types";
import type { JSX } from "react";
import { useHistoryShortcuts } from "../state/use-history-shortcuts";

interface HistoryButtonsProps {
  readonly build: BuildView | undefined;
  readonly edits: BuildEdits;
}

/** Undo and Redo buttons, and their keyboard shortcuts. */
function HistoryButtons({ build, edits }: HistoryButtonsProps): JSX.Element {
  const canUndo = build?.can_undo ?? false;
  const canRedo = build?.can_redo ?? false;
  const { handleUndo, handleRedo } = edits;
  useHistoryShortcuts({
    canRedo,
    canUndo,
    onRedo: () => {
      void handleRedo();
    },
    onUndo: () => {
      void handleUndo();
    },
  });
  return (
    <>
      <button
        type="button"
        disabled={!canUndo}
        title="Undo (Ctrl/Cmd+Z)"
        onClick={() => {
          void handleUndo();
        }}
      >
        Undo
      </button>
      <button
        type="button"
        disabled={!canRedo}
        title="Redo (Ctrl/Cmd+Shift+Z)"
        onClick={() => {
          void handleRedo();
        }}
      >
        Redo
      </button>
    </>
  );
}

export { HistoryButtons };
