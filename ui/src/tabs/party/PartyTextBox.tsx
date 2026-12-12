// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";
import type { PartyBoxView } from "../../backend/types/config";
import { useState } from "react";

interface PartyTextBoxProps {
  readonly view: PartyBoxView;
  readonly onCommit: (name: string, text: string) => void;
}

/** The text of a box. An edit applies when the box loses the focus. */
function PartyTextBox({ view, onCommit }: PartyTextBoxProps): JSX.Element {
  const [text, setText] = useState(view.text);
  return (
    <textarea
      aria-label={view.label}
      className="party-box-text"
      rows={6}
      spellCheck={false}
      value={text}
      onChange={(event) => {
        setText(event.target.value);
      }}
      onBlur={() => {
        if (text !== view.text) {
          onCommit(view.name, text);
        }
      }}
    />
  );
}

export { PartyTextBox };
