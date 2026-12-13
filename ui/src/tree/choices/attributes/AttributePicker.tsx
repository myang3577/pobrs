// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import { ATTRIBUTE_LABELS } from "./attribute-labels";
import { ChoicePanel } from "../ChoicePanel";
import type { JSX } from "react";
import type { PassiveAttribute } from "../../../backend/types";

interface AttributePickerProps {
  /** The options that the build can choose (`PassiveSpec:GetUnlockedAttributeListForNodeId`). */
  readonly options: readonly PassiveAttribute[];
  readonly onChoose: (attribute: PassiveAttribute) => void;
  readonly onClose: () => void;
}

/** Allocates an attribute node with the attribute that the user chooses. */
function AttributePicker({ options, onChoose, onClose }: AttributePickerProps): JSX.Element {
  return (
    <ChoicePanel label="Choose attribute" title="Choose attribute" onClose={onClose}>
      <ul className="mastery-options">
        {options.map((value) => (
          <li key={value}>
            <button
              type="button"
              className="mastery-option"
              onClick={() => {
                onChoose(value);
              }}
            >
              {ATTRIBUTE_LABELS[value]}
            </button>
          </li>
        ))}
      </ul>
      <p className="muted">
        Hold 1 or I for Intelligence, 2 or S for Strength, 3 or D for Dexterity when you click a
        node. Right-click an attribute node to change its attribute.
      </p>
    </ChoicePanel>
  );
}

export { AttributePicker };
