import "./notes.css";
import type { BuildEdits } from "../../state/edits/use-build-edits";
import type { JSX } from "react";
import { NotesEditor } from "./NotesEditor";
import type { TabDrafts } from "../../state/use-tab-drafts";
import { useLiveNotes } from "./use-live-notes";

/** The text of upstream above the color buttons. */
const DESCRIPTION = `You can use Ctrl +/- (or Ctrl+Scroll) to zoom in and out and Ctrl+0 to reset.
This field also supports different colors.  Using the caret symbol (^) followed by a Hex code or a number (0-9) will set the color.
Below are some common color codes PoB uses:`;

interface NotesTabProps {
  /** The notes of the build. `undefined` without a build. */
  readonly notes: string | undefined;
  readonly onSave: BuildEdits["handleSaveNotes"];
  /** Increments when New, Import, or Load replaces the build. The parent also keys by it. */
  readonly buildGeneration: number;
  readonly drafts: TabDrafts;
}

/** The notes of the build. Each change is part of the build at once. */
function NotesTab({ notes, onSave, buildGeneration, drafts }: NotesTabProps): JSX.Element {
  const [text, setText] = useLiveNotes({
    onSave,
    saved: notes ?? "",
    scope: String(buildGeneration),
    slot: drafts.notes,
  });
  return (
    <section aria-label="Notes" className="tab-panel notes-panel">
      {notes === undefined && <p className="muted">Import a build to edit its notes.</p>}
      {notes !== undefined && (
        <>
          <p className="notes-description">{DESCRIPTION}</p>
          <NotesEditor
            text={text}
            onChange={setText}
            drafts={drafts}
            buildGeneration={buildGeneration}
          />
        </>
      )}
    </section>
  );
}

export { NotesTab };
