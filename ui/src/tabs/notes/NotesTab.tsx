import type { BuildEdits } from "../../state/edits/use-build-edits";
import type { JSX } from "react";
import { NotesEditor } from "./NotesEditor";
import type { TabDrafts } from "../../state/use-tab-drafts";
import { useLiveNotes } from "./use-live-notes";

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
          <p className="muted">
            You can use Ctrl +/- (or Ctrl+Scroll) to zoom in and out and Ctrl+0 to reset. Use ^ and
            a digit, or ^x and a hexadecimal color such as ^x8888FF, to color the text.
          </p>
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
