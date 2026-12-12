// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { COLOUR_CODES, FONT_TAGS, colourTag, insertText, wrapInTag } from "./note-markup";
import type { CSSProperties, JSX } from "react";
import type { MarkupEdit, Selected } from "./note-markup";
import { useRef, useState } from "react";
import { Modal } from "../../header/modals/Modal";

interface PlannerNoteModalProps {
  readonly title: string;
  readonly initial: string;
  /** Generated text of the item in a slot, which a button inserts. */
  readonly generatedText: string | null;
  /** Saves the note. An empty note removes it. */
  readonly onSave: (note: string) => void;
  readonly onClose: () => void;
}

const HOVER_TEXT = "Click to insert tag, then type inside the curly braces.";

/** The text colour of each colour button. */
const COLOUR_STYLES: Readonly<Record<string, CSSProperties>> = Object.fromEntries(
  COLOUR_CODES.map(({ name, hex }) => [name, { color: `#${hex}` }]),
);

function saveTitle(text: string): string | undefined {
  if (text === "") {
    return "Save an empty note to remove it.";
  }
  return undefined;
}

/**
 * The editor of a note that the build planner file shows on a gem, an item slot, or a passive node
 * (upstream `main:OpenNoteEditPopup`).
 */
function PlannerNoteModal({
  title,
  initial,
  generatedText,
  onSave,
  onClose,
}: PlannerNoteModalProps): JSX.Element {
  const [text, setText] = useState(initial);
  const editRef = useRef<HTMLTextAreaElement>(null);
  function apply(change: (selected: Selected) => MarkupEdit): void {
    const edit = editRef.current;
    const start = edit?.selectionStart ?? text.length;
    const end = edit?.selectionEnd ?? text.length;
    const next = change({ end, start, text });
    setText(next.text);
    requestAnimationFrame(() => {
      editRef.current?.focus();
      editRef.current?.setSelectionRange(next.caret, next.caret);
    });
  }
  return (
    <Modal title={title} onClose={onClose}>
      <p>
        Note shown on this entry in the exported .build (BuildPlanner) file.
        <br />
        Leave blank to remove.
      </p>
      <p className="muted">Buttons below wrap the selected text in BuildPlanner markup.</p>
      <div role="group" aria-label="Font" className="import-actions">
        Font
        {FONT_TAGS.map(({ tag, label }) => (
          <button
            key={tag}
            type="button"
            title={HOVER_TEXT}
            onClick={() => {
              apply((selected) => wrapInTag(selected, `<${tag}>`));
            }}
          >
            {label}
          </button>
        ))}
      </div>
      <div role="group" aria-label="Colour" className="import-actions">
        Colour
        {COLOUR_CODES.map(({ name, hex }) => (
          <button
            key={name}
            type="button"
            title={HOVER_TEXT}
            style={COLOUR_STYLES[name]}
            onClick={() => {
              apply((selected) => wrapInTag(selected, colourTag(hex)));
            }}
          >
            {name}
          </button>
        ))}
      </div>
      {generatedText !== null && (
        <button
          type="button"
          title="Insert the generated item text at the caret"
          onClick={() => {
            apply((selected) => insertText(selected, generatedText));
          }}
        >
          Add Item Text
        </button>
      )}
      <textarea
        ref={editRef}
        aria-label="Note"
        rows={12}
        value={text}
        onChange={(event) => {
          setText(event.target.value);
        }}
      />
      <div className="import-actions">
        <button
          type="button"
          title={saveTitle(text)}
          onClick={() => {
            onSave(text);
          }}
        >
          Save
        </button>
        <button type="button" onClick={onClose}>
          Cancel
        </button>
      </div>
    </Modal>
  );
}

export { PlannerNoteModal };
