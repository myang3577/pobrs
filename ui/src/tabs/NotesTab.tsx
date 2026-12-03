import type { BuildView } from "../backend/types";
import type { JSX } from "react";

/** Build notes as plain text. */
function NotesTab({ build }: { readonly build: BuildView | undefined }): JSX.Element {
  const notes = build?.notes ?? "";
  return (
    <section aria-label="Notes" className="tab-panel">
      {notes === "" && <p className="muted">No notes.</p>}
      {notes !== "" && <pre className="notes">{notes}</pre>}
    </section>
  );
}

export { NotesTab };
