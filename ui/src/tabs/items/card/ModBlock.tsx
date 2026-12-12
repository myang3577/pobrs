// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { ItemMod } from "./item-display";
import type { JSX } from "react";
import { withKeys } from "../../../shared/with-keys";

interface ModBlockProps {
  readonly mods: readonly ItemMod[];
  readonly label: string;
  /** Turns a line off or on. Without it, the lines do not respond to clicks. */
  readonly onToggle?: ((mod: ItemMod) => void) | undefined;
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

function toggleTitle(disabled: boolean): string {
  if (disabled) {
    return "Click to turn this line on";
  }
  return "Click to turn this line off";
}

/** The text of `mod`, as a button that turns the line off or on when `onToggle` is given. */
function modText(mod: ItemMod, onToggle: ModBlockProps["onToggle"]): JSX.Element | string {
  // A line that the item text does not hold cannot change.
  if (onToggle === undefined || mod.source === null) {
    return mod.text;
  }
  return (
    <button
      type="button"
      className="item-mod-toggle"
      aria-pressed={mod.disabled}
      title={toggleTitle(mod.disabled)}
      onClick={() => {
        onToggle(mod);
      }}
    >
      {mod.text}
    </button>
  );
}

/** One block of mod lines, colored by kind. Nothing shows for an empty list. */
function ModBlock({ mods, label, onToggle }: ModBlockProps): JSX.Element | undefined {
  if (mods.length === 0) {
    return undefined;
  }
  return (
    <ul className="item-card-block" aria-label={label}>
      {withKeys(mods, (mod) => mod.text).map(({ item, key }) => (
        <li key={key} className={modClassName(item)}>
          {modText(item, onToggle)}
          {!item.supported && <span className="item-mod-note"> (not supported)</span>}
        </li>
      ))}
    </ul>
  );
}

export { ModBlock };
