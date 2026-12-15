// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, and events are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX, ReactNode } from "react";
import { useId } from "react";

interface SlotChoice {
  readonly id: number;
  readonly title: string;
}

interface SlotSelectRowProps {
  readonly label: string;
  readonly name: string;
  readonly itemId: number | undefined;
  readonly items: readonly SlotChoice[];
  readonly onChange: (value: string) => void;
  readonly onFocus?: (() => void) | undefined;
  readonly before?: ReactNode;
  readonly after?: ReactNode;
}

const NO_CHOICES = 0;

/**
 * One row of upstream's slot list (`ItemSlotControl`): "Label:", then a drop-down with "None" and
 * the items that fit. The drop-down is disabled when no item fits.
 */
function SlotSelectRow({
  label,
  name,
  itemId,
  items,
  onChange,
  onFocus,
  before,
  after,
}: SlotSelectRowProps): JSX.Element {
  const id = useId();
  return (
    <div className="slot-select-row">
      <label htmlFor={id}>{label}:</label>
      {before}
      <select
        id={id}
        aria-label={name}
        value={itemId ?? ""}
        disabled={items.length === NO_CHOICES}
        onFocus={onFocus}
        onChange={(event) => {
          onChange(event.currentTarget.value);
        }}
      >
        <option value="">None</option>
        {items.map((item) => (
          <option key={item.id} value={item.id}>
            {item.title}
          </option>
        ))}
      </select>
      {after}
    </div>
  );
}

export { SlotSelectRow };
export type { SlotChoice };
