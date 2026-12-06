import type { JSX, ReactNode } from "react";
import { ItemCard } from "./ItemCard";
import type { StatDelta } from "../../../backend/types";

interface CardLayoutProps {
  /** Raw item text for the card. No card shows when it is undefined. */
  readonly raw: string | undefined;
  /** Optional stat diff deltas displayed inside the item card. */
  readonly deltas?: readonly StatDelta[] | undefined;
  /** Optional target slot label for the stat diff block. */
  readonly diffSlot?: string | undefined;
  readonly children: ReactNode;
}

/** Content with the item card of `raw` beside it. */
function CardLayout({ raw, deltas, diffSlot, children }: CardLayoutProps): JSX.Element {
  return (
    <div className="card-layout">
      <div className="card-layout-content">{children}</div>
      {raw !== undefined && (
        <div className="item-card-preview">
          <ItemCard raw={raw} deltas={deltas} diffSlot={diffSlot} />
        </div>
      )}
    </div>
  );
}

export { CardLayout };
