// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { ATTRIBUTE_LABELS } from "./attribute-labels";
import { AllocateActions } from "../AllocateActions";
import type { JSX } from "react";
import { Modal } from "../../../header/modals/Modal";
import type { PassiveAttribute } from "../../../backend/types";
import { useState } from "react";

interface AttributePickerProps {
  /** The options that the build can choose (`PassiveSpec:GetUnlockedAttributeListForNodeId`). */
  readonly options: readonly PassiveAttribute[];
  readonly onChoose: (attribute: PassiveAttribute) => void;
  readonly onClose: () => void;
}

/**
 * The `Choose Attribute` popup of upstream `PoE` 2 `TreeTab:ModifyAttributePopup`: a drop-down,
 * Allocate, Cancel, and the hotkey help.
 */
function AttributePicker({ options, onChoose, onClose }: AttributePickerProps): JSX.Element {
  const [first] = options;
  const [selected, setSelected] = useState(first);
  return (
    <Modal title="Choose Attribute" onClose={onClose} closeButton={false}>
      <select
        aria-label="Attribute"
        value={selected}
        onChange={(event) => {
          setSelected(options.find((value) => value === event.currentTarget.value));
        }}
      >
        {options.map((value) => (
          <option key={value} value={value}>
            {ATTRIBUTE_LABELS[value]}
          </option>
        ))}
      </select>
      <AllocateActions selected={selected} onAllocate={onChoose} onCancel={onClose} />
      <p className="muted">
        You can switch attributes quicker by holding hotkeys while allocating:
        <br />
        &quot;1&quot; or &quot;I&quot; for Intelligence, &quot;2&quot; or &quot;S&quot; for
        Strength, &quot;3&quot; or &quot;D&quot; for Dexterity
      </p>
      <p className="muted">
        Right-click an allocated node to toggle attribute types or to set an unallocated node to
        your last used attribute
      </p>
    </Modal>
  );
}

export { AttributePicker };
