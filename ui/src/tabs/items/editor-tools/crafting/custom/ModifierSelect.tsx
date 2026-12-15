// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// DOM events are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { CardLayout } from "../../../card/CardLayout";
import type { JSX } from "react";
import type { ModifierEntry } from "./add-modifier";
import { useTierPreview } from "../affix/use-tier-preview";

interface ModifierSelectProps {
  readonly itemId: number;
  readonly entries: readonly ModifierEntry[];
  readonly selected: ModifierEntry | undefined;
  readonly onSelect: (tierId: string) => void;
}

/** The "Modifier:" drop-down of a source, with the item that the modifier gives. */
function ModifierSelect({ itemId, entries, selected, onSelect }: ModifierSelectProps): JSX.Element {
  const preview = useTierPreview(itemId, selected?.tier.id);
  return (
    <CardLayout raw={preview.raw} diffs={preview.diffs}>
      <label className="item-control-row">
        <span>Modifier:</span>
        <select
          value={selected?.tier.id ?? ""}
          onChange={(event) => {
            onSelect(event.target.value);
          }}
        >
          {entries.map((entry) => (
            <option key={entry.tier.id} value={entry.tier.id}>
              {entry.label}
            </option>
          ))}
        </select>
      </label>
    </CardLayout>
  );
}

export { ModifierSelect };
