// Viewport clamping offsets and scroll step read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props and DOM elements are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, CellBreakdown, TreeGraphView } from "../../../../backend/types";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { BreakdownTableBody } from "./BreakdownTableBody";
import { BreakdownText } from "./BreakdownText";
import type { JSX } from "react";
import { withKeys } from "../../../../shared/with-keys";

interface CellBreakdownPanelProps {
  readonly breakdown: CellBreakdown;
  readonly anchorRect: DOMRect | undefined;
  readonly anchorElement?: HTMLElement | undefined;
  readonly pinned: boolean;
  readonly build?: BuildView | undefined;
  readonly tree?: TreeGraphView | undefined;
  readonly onDismiss: () => void;
}

const ANCHOR_GAP_PX = 5;
const SCROLL_STEP_PX = 80;

function positiveOr(value: number, fallback: number): number {
  if (value > 0) {
    return value;
  }
  return fallback;
}

function computePopupPosition(
  anchorRect: DOMRect,
  popup: HTMLElement,
): { readonly left: number; readonly top: number } {
  const vw = positiveOr(globalThis.innerWidth, 1280);
  const vh = positiveOr(globalThis.innerHeight, 800);
  const width = positiveOr(popup.offsetWidth, 320);
  const height = Math.min(positiveOr(popup.offsetHeight, 200), vh);
  let left = anchorRect.right + ANCHOR_GAP_PX;
  if (left + width > vw) {
    left = Math.max(0, anchorRect.left - ANCHOR_GAP_PX - width);
  }
  const top = Math.max(0, Math.min(anchorRect.top, vh - height));
  return { left, top };
}

function handleScrollKey(event: KeyboardEvent, popup: HTMLElement, onDismiss: () => void): void {
  if (event.key === "Escape") {
    onDismiss();
    return;
  }
  const pageStep = positiveOr(popup.clientHeight, SCROLL_STEP_PX * 3);
  const deltas: Readonly<Record<string, number>> = {
    ArrowDown: SCROLL_STEP_PX,
    ArrowUp: -SCROLL_STEP_PX,
    PageDown: pageStep,
    PageUp: -pageStep,
  };
  const delta = deltas[event.key];
  if (delta !== undefined) {
    event.preventDefault();
    popup.scrollTop += delta;
  }
}

interface PinnedEventsInput {
  readonly pinned: boolean;
  readonly popupRef: React.RefObject<HTMLElement | null>;
  readonly anchorElement: HTMLElement | undefined;
  readonly onDismiss: () => void;
}

function usePinnedPopupEvents({
  pinned,
  popupRef,
  anchorElement,
  onDismiss,
}: PinnedEventsInput): void {
  useEffect(() => {
    function handleMouseDown(event: MouseEvent): void {
      if (!(event.target instanceof Node)) {
        return;
      }
      if (
        popupRef.current?.contains(event.target) === true ||
        anchorElement?.contains(event.target) === true
      ) {
        return;
      }
      onDismiss();
    }
    function handleKeyDown(event: KeyboardEvent): void {
      const popup = popupRef.current;
      if (popup !== null) {
        handleScrollKey(event, popup, onDismiss);
      }
    }
    if (pinned) {
      globalThis.addEventListener("mousedown", handleMouseDown);
      globalThis.addEventListener("keydown", handleKeyDown);
    }
    return (): void => {
      globalThis.removeEventListener("mousedown", handleMouseDown);
      globalThis.removeEventListener("keydown", handleKeyDown);
    };
  }, [anchorElement, onDismiss, pinned, popupRef]);
}

function popupPositionStyle(
  anchorRect: DOMRect | undefined,
  pos: { readonly left: number; readonly top: number },
): React.CSSProperties | undefined {
  if (anchorRect === undefined) {
    return undefined;
  }
  return { left: `${pos.left}px`, top: `${pos.top}px` };
}

/**
 * Source-cell-anchored breakdown popup (`CalcBreakdownControl.lua:700-799`).
 * - Fit-to-content width, placed 5px right of the source cell, flipping left when needed,
 *   clamped vertically, with its own scrollbar when taller than the viewport.
 * - Starts directly with the first breakdown part (no title header or Close button).
 * - Dismisses on outside click when pinned, and handles scroll keys while pinned.
 */
function CellBreakdownPanel({
  breakdown,
  anchorRect,
  anchorElement,
  pinned,
  build,
  tree,
  onDismiss,
}: CellBreakdownPanelProps): JSX.Element {
  const popupRef = useRef<HTMLElement>(null);
  const [pos, setPos] = useState<{ readonly left: number; readonly top: number }>({
    left: (anchorRect?.right ?? 0) + ANCHOR_GAP_PX,
    top: anchorRect?.top ?? 0,
  });

  useLayoutEffect(() => {
    const popup = popupRef.current;
    if (anchorRect !== undefined && popup !== null) {
      setPos(computePopupPosition(anchorRect, popup));
    }
  }, [anchorRect, breakdown]);

  usePinnedPopupEvents({ anchorElement, onDismiss, pinned, popupRef });

  const style = useMemo(() => popupPositionStyle(anchorRect, pos), [anchorRect, pos]);

  return (
    <section
      ref={popupRef}
      aria-label="Stat Breakdown"
      className="calc-breakdown-popup"
      data-pinned={String(pinned)}
      style={style}
    >
      {withKeys(breakdown.parts, (part) => part.label ?? "").map(({ item, key }) => (
        <div key={key} className="calc-breakdown-part">
          {item.breakdown !== undefined && (
            <BreakdownText breakdown={item.breakdown} build={build} tree={tree} />
          )}
          {item.mod_table !== undefined && (
            <BreakdownTableBody table={item.mod_table} build={build} tree={tree} />
          )}
        </div>
      ))}
    </section>
  );
}

export { CellBreakdownPanel };
