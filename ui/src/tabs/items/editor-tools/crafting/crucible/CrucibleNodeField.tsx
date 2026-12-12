import type { CrucibleNode } from "../../../../../backend/types/affixes";
import type { JSX } from "react";
import { useCallback } from "react";

interface CrucibleNodeFieldProps {
  readonly node: CrucibleNode;
  readonly index: number;
  readonly value: string;
  readonly disabled: boolean;
  readonly onChange: (index: number, value: string) => void;
}

interface SelectionEvent {
  readonly target: { readonly value: string };
}

const FIRST_NODE_NUMBER = 1;

function CrucibleNodeField({
  node,
  index,
  value,
  disabled,
  onChange,
}: CrucibleNodeFieldProps): JSX.Element {
  const select = useCallback(
    (event: SelectionEvent) => {
      onChange(index, event.target.value);
    },
    [index, onChange],
  );
  return (
    <label className="item-control-row">
      {`Node ${index + FIRST_NODE_NUMBER}`}
      <select value={value} disabled={disabled} onChange={select}>
        <option value="">None</option>
        {node.options.map((option) => (
          <option key={option.id} value={option.id}>
            {option.label}
          </option>
        ))}
      </select>
    </label>
  );
}

export { CrucibleNodeField };
