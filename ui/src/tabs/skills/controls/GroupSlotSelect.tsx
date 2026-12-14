// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Null mirrors Rust Option<String> IPC parameters.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";
import { groupSlotChoices } from "./group-slots";

const SLOT_TOOLTIP =
  "Select the item in which this skill is socketed.\nThis will allow the skill to benefit from modifiers on the item that affect socketed gems.";

/** The empty choice is `None`. */
function slotOf(value: string): string | null {
  if (value === "") {
    return null;
  }
  return value;
}

interface GroupSlotSelectProps {
  readonly slot: string | null;
  readonly groupTitle: string;
  /** A granted group stays in the slot of its source. */
  readonly disabled: boolean;
  readonly onChange: (slot: string | null) => void;
}

/** The `Socketed in:` drop-down of a `PoE` 1 skill group. */
function GroupSlotSelect({
  slot,
  groupTitle,
  disabled,
  onChange,
}: GroupSlotSelectProps): JSX.Element {
  return (
    <label className="gem-field">
      Socketed in:{" "}
      <select
        aria-label={`Socketed in of ${groupTitle}`}
        title={SLOT_TOOLTIP}
        value={slot ?? ""}
        disabled={disabled}
        onChange={({ target }) => {
          onChange(slotOf(target.value));
        }}
      >
        <option value="">None</option>
        {groupSlotChoices(slot).map((choice) => (
          <option key={choice.slot} value={choice.slot}>
            {choice.label}
          </option>
        ))}
      </select>
    </label>
  );
}

export { GroupSlotSelect };
