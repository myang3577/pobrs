// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { ItemSide } from "./item-rows";
import type { JSX } from "react";

interface ItemNameProps {
  readonly side: ItemSide | undefined;
  /** Shows the card of the item. */
  readonly onPreview: (side: ItemSide) => void;
  /** Hides the card. */
  readonly onHide: () => void;
}

/** The name of an item in its rarity colour. Hover or focus shows its card. */
function ItemName({ side, onPreview, onHide }: ItemNameProps): JSX.Element {
  if (side === undefined) {
    return <span className="muted">(empty)</span>;
  }
  return (
    <button
      type="button"
      className={`item-card-${side.rarity} compare-item-name`}
      onMouseEnter={() => {
        onPreview(side);
      }}
      onFocus={() => {
        onPreview(side);
      }}
      onMouseLeave={() => {
        onHide();
      }}
      onBlur={() => {
        onHide();
      }}
    >
      {side.title}
    </button>
  );
}

export { ItemName };
