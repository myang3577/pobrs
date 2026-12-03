import type { BuildEdits } from "../../state/use-build-edits";
import type { BuildView } from "../../backend/types";
import type { JSX } from "react";
import { NotesEditor } from "./NotesEditor";

interface NotesTabProps {
  readonly build: BuildView | undefined;
  readonly edits: BuildEdits;
}

/** Editable build notes. */
function NotesTab({ build, edits }: NotesTabProps): JSX.Element {
  const notes = build?.notes ?? "";
  return (
    <section aria-label="Notes" className="tab-panel">
      {build === undefined && <p className="muted">Import a build to edit its notes.</p>}
      {build !== undefined && (
        <NotesEditor key={notes} saved={notes} onSave={edits.handleSaveNotes} />
      )}
    </section>
  );
}

export { NotesTab };
