import type { JSX } from "react";
import { useMemo } from "react";
import { visibleNoteParts } from "./preview-notes";

const EMPTY = 0;

interface PreviewNotesProps {
  readonly notes: string;
}

/** Read-only build notes with PoB color codes rendered. Hidden when notes are empty. */
function PreviewNotes({ notes }: PreviewNotesProps): JSX.Element | undefined {
  const parts = useMemo(() => visibleNoteParts(notes), [notes]);
  if (parts.length === EMPTY) {
    return undefined;
  }
  return (
    <section aria-label="Notes" className="preview-section preview-notes">
      <h2 className="preview-section-title">Notes</h2>
      <pre className="preview-notes-text">
        {parts.map((part) => (
          <span key={part.key} style={part.style}>
            {part.text}
          </span>
        ))}
      </pre>
    </section>
  );
}

export { PreviewNotes };
