// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ItemSide } from "./item-rows";
import type { JSX } from "react";

interface ItemNameProps {
  readonly side: ItemSide | undefined;
  /** Shows the card of the item next to the name. */
  readonly onPreview: (side: ItemSide, anchor: HTMLElement) => void;
  /** Hides the card. */
  readonly onHide: () => void;
}

/** The warning of upstream `DrawItems` after a jewel in a tree socket that the build lacks. */
const MISSING_NODE_TEXT = "  (tree missing allocated node)";

/** The name of an item in its rarity colour. Hover or focus shows its card. */
function ItemName({ side, onPreview, onHide }: ItemNameProps): JSX.Element {
  if (side === undefined) {
    return <span className="muted">(empty)</span>;
  }
  return (
    <button
      type="button"
      className={`item-card-${side.rarity} compare-item-name`}
      onMouseEnter={(event) => {
        onPreview(side, event.currentTarget);
      }}
      onFocus={(event) => {
        onPreview(side, event.currentTarget);
      }}
      onMouseLeave={() => {
        onHide();
      }}
      onBlur={() => {
        onHide();
      }}
    >
      {side.title}
      {side.unallocated && <span className="compare-item-warning">{MISSING_NODE_TEXT}</span>}
    </button>
  );
}

export { ItemName, MISSING_NODE_TEXT };
