// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { COLOR_TAGS, FONT_TAGS, colorTagOf, insertMarkup } from "./note-markup";
import type { CSSProperties, JSX } from "react";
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

/** The index of the first character of a text. */
const TEXT_START = 0;

const HOVER_TEXT = "Click to insert tag, then type inside the curly braces.";

/** The text colour of each colour button. */
const COLOUR_STYLES: Readonly<Record<string, CSSProperties>> = Object.fromEntries(
  COLOR_TAGS.map(({ label, hex }) => [label, { color: `#${hex}` }]),
);

interface Selection {
  readonly start: number;
  readonly end: number;
}

/** The text with `inserted` in place of the selection, and the caret after it. */
function insertAtCaret(
  text: string,
  selection: Selection,
  inserted: string,
): { readonly text: string; readonly caret: number } {
  const before = text.slice(TEXT_START, selection.start);
  return {
    caret: before.length + inserted.length,
    text: `${before}${inserted}${text.slice(selection.end)}`,
  };
}

function saveTitle(text: string): string | undefined {
  if (text === "") {
    return "Save an empty note to remove it.";
  }
  return undefined;
}

/**
 * The editor of a note that the build planner file shows on a gem or an item slot (upstream
 * `main:OpenNoteEditPopup`).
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
  function apply(
    change: (selection: Selection) => { readonly text: string; readonly caret: number },
  ): void {
    const edit = editRef.current;
    const start = edit?.selectionStart ?? text.length;
    const end = edit?.selectionEnd ?? text.length;
    const next = change({ end, start });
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
              apply((selection) => insertMarkup(text, selection, `<${tag}>`));
            }}
          >
            {label}
          </button>
        ))}
      </div>
      <div role="group" aria-label="Colour" className="import-actions">
        Colour
        {COLOR_TAGS.map(({ label, hex }) => (
          <button
            key={label}
            type="button"
            title={HOVER_TEXT}
            style={COLOUR_STYLES[label]}
            onClick={() => {
              apply((selection) => insertMarkup(text, selection, colorTagOf(hex)));
            }}
          >
            {label}
          </button>
        ))}
      </div>
      {generatedText !== null && (
        <button
          type="button"
          title="Insert the generated item text at the caret"
          onClick={() => {
            apply((selection) => insertAtCaret(text, selection, generatedText));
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
