// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { JSX } from "react";
import type { PassiveAttribute } from "../../backend/types";

const ATTRIBUTES: readonly { readonly label: string; readonly value: PassiveAttribute }[] = [
  { label: "Strength", value: "strength" },
  { label: "Dexterity", value: "dexterity" },
  { label: "Intelligence", value: "intelligence" },
];

interface AttributePickerProps {
  readonly onChoose: (attribute: PassiveAttribute) => void;
  readonly onClose: () => void;
}

/** Allocates an attribute node with the attribute that the user chooses. */
function AttributePicker({ onChoose, onClose }: AttributePickerProps): JSX.Element {
  return (
    <aside className="mastery-panel" aria-label="Choose attribute">
      <div className="mastery-panel-head">
        <strong>Choose attribute</strong>
        <button type="button" onClick={onClose}>
          Close
        </button>
      </div>
      <ul className="mastery-options">
        {ATTRIBUTES.map(({ label, value }) => (
          <li key={value}>
            <button
              type="button"
              className="mastery-option"
              onClick={() => {
                onChoose(value);
              }}
            >
              {label}
            </button>
          </li>
        ))}
      </ul>
      <p className="muted">
        Hold 1 or I for Intelligence, 2 or S for Strength, 3 or D for Dexterity when you click a
        node. Right-click an attribute node to change its attribute.
      </p>
    </aside>
  );
}

export { AttributePicker };
