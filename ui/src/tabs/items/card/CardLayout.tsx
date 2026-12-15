import type { JSX, ReactNode } from "react";
import { ItemCard } from "./ItemCard";
import type { ItemSlotDiff } from "./slot-diff";
import type { ResolvedBase } from "./item-display";
import { ViewportTooltip } from "../../../shared/anchored-layer/ViewportTooltip";
import { useRef } from "react";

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
  /** Whether a click on a modifier line of a build item turns it off or on. */
  readonly toggleable?: boolean | undefined;
  /**
   * Floats the preview beside the content, clamped inside the window, as upstream list tooltips.
   */
  readonly floating?: boolean | undefined;
  readonly children: ReactNode;
}

function previewCard(props: CardLayoutProps): JSX.Element | undefined {
  if (props.raw === undefined) {
    return undefined;
  }
  return (
    <ItemCard
      raw={props.raw}
      base={props.base}
      itemId={props.itemId}
      ranges={props.ranges}
      diffs={props.diffs}
      toggleable={props.toggleable}
    />
  );
}

/** Content with the item card of `raw` beside it (inline in dialogs, or floating beside lists). */
function CardLayout(props: CardLayoutProps): JSX.Element {
  const { floating = false, children } = props;
  const contentRef = useRef<HTMLDivElement>(null);
  const card = previewCard(props);
  return (
    <div className="card-layout">
      <div ref={contentRef} className="card-layout-content">
        {children}
      </div>
      {card !== undefined && floating && (
        <ViewportTooltip anchorRef={contentRef} className="item-card-preview item-card-floating">
          {card}
        </ViewportTooltip>
      )}
      {card !== undefined && !floating && <div className="item-card-preview">{card}</div>}
    </div>
  );
}

export { CardLayout };
