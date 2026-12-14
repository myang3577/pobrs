// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { FocusEvent, MouseEvent } from "react";
import { useState } from "react";

/** Gap between a row and its tooltip, in pixels. */
const TOOLTIP_GAP = 8;

/** The monster row under the pointer or focus, and the viewport point of its tooltip. */
interface HoveredRow {
  readonly id: string;
  readonly left: number;
  readonly top: number;
}

interface RowHoverHandlers {
  readonly onMouseEnter: (event: MouseEvent<HTMLElement>) => void;
  readonly onMouseLeave: () => void;
  readonly onFocus: (event: FocusEvent<HTMLElement>) => void;
  readonly onBlur: () => void;
}

/** Tracks the hovered or focused monster row of a list. */
function useHoveredMonster(): {
  readonly hovered: HoveredRow | undefined;
  readonly rowHandlers: (id: string) => RowHoverHandlers;
} {
  const [hovered, setHovered] = useState<HoveredRow>();
  function show(id: string, row: HTMLElement): void {
    const rect = row.getBoundingClientRect();
    setHovered({ id, left: rect.right + TOOLTIP_GAP, top: rect.top });
  }
  function hide(): void {
    setHovered(undefined);
  }
  return {
    hovered,
    rowHandlers: (id) => ({
      onBlur: hide,
      onFocus: (event) => {
        show(id, event.currentTarget);
      },
      onMouseEnter: (event) => {
        show(id, event.currentTarget);
      },
      onMouseLeave: hide,
    }),
  };
}

export { useHoveredMonster };
export type { HoveredRow };
