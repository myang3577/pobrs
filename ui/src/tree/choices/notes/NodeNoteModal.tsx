// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// DOM nodes and events are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import {
  COLOR_TAGS,
  FONT_TAGS,
  colorTagOf,
  insertMarkup,
} from "../../../shared/planner-note/note-markup";
import type { CSSProperties, JSX } from "react";
import { useRef, useState } from "react";
import { Modal } from "../../../header/modals/Modal";

interface NodeNoteModalProps {
  readonly nodeId: number;
  /** The name of the node. */
  readonly nodeName: string;
  readonly initial: string | undefined;
  /** Saves the note. An empty note removes it. */
  readonly onSave: (nodeId: number, text: string) => void;
  readonly onClose: () => void;
}

/** The text color of each color button, which shows the color it inserts. */
const COLOR_STYLES: ReadonlyMap<string, CSSProperties> = new Map(
  COLOR_TAGS.map(({ hex }) => [hex, { color: `#${hex}` }]),
);

const MARKUP_TIP = "Click to insert tag, then type inside the curly braces.";

/**
 * The note editor of upstream `main:OpenNoteEditPopup`: the note that the `PoE` 2 `.build` export
 * shows on the node, with buttons that wrap the selection in BuildPlanner markup.
 */
function NodeNoteModal(props: NodeNoteModalProps): JSX.Element {
  const { nodeId, nodeName, initial, onSave, onClose } = props;
  const [text, setText] = useState(initial ?? "");
  const editRef = useRef<HTMLTextAreaElement>(null);

  function wrapSelection(openTag: string): void {
    const edit = editRef.current;
    const selection = {
      end: edit?.selectionEnd ?? text.length,
      start: edit?.selectionStart ?? text.length,
    };
    const next = insertMarkup(text, selection, openTag);
    setText(next.text);
    globalThis.requestAnimationFrame(() => {
      edit?.focus();
      edit?.setSelectionRange(next.caret, next.caret);
    });
  }

  return (
    <Modal title={`Note: ${nodeName}`} onClose={onClose}>
      <p className="muted">
        Note shown on this entry in the exported .build (BuildPlanner) file. Leave blank to remove.
        Buttons below wrap the selected text in BuildPlanner markup.
      </p>
      <div className="node-note-markup" role="group" aria-label="Font">
        Font
        {FONT_TAGS.map(({ label, tag }) => (
          <button
            key={tag}
            type="button"
            title={MARKUP_TIP}
            onClick={() => {
              wrapSelection(`<${tag}>`);
            }}
          >
            {label}
          </button>
        ))}
      </div>
      <div className="node-note-markup" role="group" aria-label="Colour">
        Colour
        {COLOR_TAGS.map(({ hex, label }) => (
          <button
            key={label}
            type="button"
            title={MARKUP_TIP}
            style={COLOR_STYLES.get(hex)}
            onClick={() => {
              wrapSelection(colorTagOf(hex));
            }}
          >
            {label}
          </button>
        ))}
      </div>
      <textarea
        ref={editRef}
        aria-label="Node note"
        rows={10}
        value={text}
        onChange={(event) => {
          setText(event.target.value);
        }}
      />
      <div className="modal-actions">
        <button
          type="button"
          title="Save an empty note to remove it."
          onClick={() => {
            onSave(nodeId, text);
            onClose();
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

export { NodeNoteModal };
