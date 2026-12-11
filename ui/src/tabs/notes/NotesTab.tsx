import type { BuildEdits } from "../../state/use-build-edits";
import type { BuildView } from "../../backend/types";
import type { JSX } from "react";
import { NotesEditor } from "./NotesEditor";
import type { TabDrafts } from "../../state/use-tab-drafts";
import { notesScope } from "../../state/use-tab-drafts";

interface NotesTabProps {
  readonly build: BuildView | undefined;
  readonly edits: BuildEdits;
  /** Increments when New, Import, or Load replaces the build. */
  readonly buildGeneration: number;
  readonly drafts: TabDrafts;
}

/** Editable build notes. */
function NotesTab({ build, edits, buildGeneration, drafts }: NotesTabProps): JSX.Element {
  const notes = build?.notes ?? "";
  return (
    <section aria-label="Notes" className="tab-panel">
      {build === undefined && <p className="muted">Import a build to edit its notes.</p>}
      {build !== undefined && (
        <NotesEditor
          key={notes}
          saved={notes}
          draftSlot={drafts.notes}
          draftScope={notesScope(buildGeneration, build)}
          onSave={edits.handleSaveNotes}
        />
      )}
    </section>
  );
}

export { NotesTab };
