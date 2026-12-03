import type { JSX, ReactNode } from "react";
import { ItemCard } from "./ItemCard";

interface CardLayoutProps {
  /** Raw item text for the card. No card shows when it is undefined. */
  readonly raw: string | undefined;
  readonly children: ReactNode;
}

/** Content with the item card of `raw` beside it. */
function CardLayout({ raw, children }: CardLayoutProps): JSX.Element {
  return (
    <div className="card-layout">
      <div className="card-layout-content">{children}</div>
      {raw !== undefined && (
        <div className="item-card-preview">
          <ItemCard raw={raw} />
        </div>
      )}
    </div>
  );
}

export { CardLayout };
