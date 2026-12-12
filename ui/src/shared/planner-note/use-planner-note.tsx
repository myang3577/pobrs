// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { PlannerNote, PlannerNoteTarget } from "../../backend/types/build-files";
import type { JSX } from "react";
import { PlannerNoteModal } from "./PlannerNoteModal";
import { useState } from "react";

/** The commands that the note editor uses. */
interface PlannerNoteEdits {
  readonly readBuildPlannerNote: (target: PlannerNoteTarget) => Promise<PlannerNote>;
  readonly handleSetBuildPlannerNote: (target: PlannerNoteTarget, note: string) => Promise<boolean>;
}

/** An open editor: its target, its title, and the note when it opened. */
interface OpenNote extends PlannerNote {
  readonly target: PlannerNoteTarget;
  readonly title: string;
}

interface PlannerNoteEditor {
  /** Reads the note of the target and opens its editor. */
  readonly edit: (target: PlannerNoteTarget, title: string) => void;
  /** The open editor. `undefined` when none is open. */
  readonly element: JSX.Element | undefined;
}

/** The note editor of gems or item slots. Without `edits`, no editor opens. */
function usePlannerNoteEditor(edits: PlannerNoteEdits | undefined): PlannerNoteEditor {
  const [open, setOpen] = useState<OpenNote>();
  function handleClose(): void {
    setOpen(undefined);
  }
  function handleSave(note: string): void {
    if (open !== undefined && edits !== undefined) {
      setOpen(undefined);
      void edits.handleSetBuildPlannerNote(open.target, note);
    }
  }
  const element = open && (
    <PlannerNoteModal
      title={open.title}
      initial={open.note}
      generatedText={open.generated_text}
      onSave={handleSave}
      onClose={handleClose}
    />
  );
  return {
    edit: (target, title) => {
      if (edits === undefined) {
        return;
      }
      void (async (): Promise<void> => {
        const note = await edits.readBuildPlannerNote(target);
        setOpen({ ...note, target, title });
      })();
    },
    element,
  };
}

export { usePlannerNoteEditor };
export type { PlannerNoteEdits };
