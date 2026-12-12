// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { ItemMod } from "./item-display";
import type { JSX } from "react";
import { withKeys } from "../../../shared/with-keys";

interface ModBlockProps {
  readonly mods: readonly ItemMod[];
  readonly label: string;
}

function modClassName({ disabled, kind, supported }: ItemMod): string {
  if (disabled) {
    return "item-mod item-mod-disabled";
  }
  if (!supported) {
    return "item-mod item-mod-unsupported";
  }
  return `item-mod item-mod-${kind}`;
}

/** One block of mod lines, colored by kind. Nothing shows for an empty list. */
function ModBlock({ mods, label }: ModBlockProps): JSX.Element | undefined {
  if (mods.length === 0) {
    return undefined;
  }
  return (
    <ul className="item-card-block" aria-label={label}>
      {withKeys(mods, (mod) => mod.text).map(({ item, key }) => (
        <li key={key} className={modClassName(item)}>
          {item.text}
          {!item.supported && <span className="item-mod-note"> (not supported)</span>}
        </li>
      ))}
    </ul>
  );
}

export { ModBlock };
