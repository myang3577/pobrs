import type { JSX, ReactNode } from "react";
import { ItemCard } from "./ItemCard";
import type { ItemSlotDiff } from "./slot-diff";
import type { ResolvedBase } from "./item-display";

interface CardLayoutProps {
  /** Raw item text for the card. No card shows when it is undefined. */
  readonly raw: string | undefined;
  /** Resolved base of the item, when the backend knows the item. */
  readonly base?: ResolvedBase | undefined;
  /** ID of the item of the build that has this text. */
  readonly itemId?: number | undefined;
  /** Whether the card shows the ranges of the modifiers. */
  readonly ranges?: boolean | undefined;
  /** Optional stat diff sections displayed inside the item card. */
  readonly diffs?: readonly ItemSlotDiff[] | undefined;
  readonly children: ReactNode;
}

/** Content with the item card of `raw` beside it. */
function CardLayout({ raw, base, itemId, ranges, diffs, children }: CardLayoutProps): JSX.Element {
  return (
    <div className="card-layout">
      <div className="card-layout-content">{children}</div>
      {raw !== undefined && (
        <div className="item-card-preview">
          <ItemCard raw={raw} base={base} itemId={itemId} ranges={ranges} diffs={diffs} />
        </div>
      )}
    </div>
  );
}

export { CardLayout };
