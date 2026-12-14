// Context for Calcs section pop-out overlays rendered across all build tabs.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { CalcSectionView, CalcsSkillTarget } from "../../../../backend/types";
import { createContext, useContext } from "react";

interface CalcsOverlayActions {
  /** IDs of sections currently popped out into floating overlays. */
  readonly poppedOutIds: ReadonlySet<string>;
  /** Pops a section out of the Calcs grid into a floating draggable overlay at `rect`. */
  readonly openOverlay: (section: CalcSectionView, rect: DOMRect, target: CalcsSkillTarget) => void;
  /** Pushes the latest Calcs sections and target so overlays stay in sync. */
  readonly syncCalcsSnapshot: (
    sections: readonly CalcSectionView[],
    target: CalcsSkillTarget,
  ) => void;
}

const EMPTY_IDS: ReadonlySet<string> = new Set();

function noop(): void {
  // Default context action when rendered without a provider.
}

const DEFAULT_ACTIONS: CalcsOverlayActions = {
  openOverlay: noop,
  poppedOutIds: EMPTY_IDS,
  syncCalcsSnapshot: noop,
};

const CalcsOverlayContext = createContext<CalcsOverlayActions>(DEFAULT_ACTIONS);

function useCalcsOverlays(): CalcsOverlayActions {
  return useContext(CalcsOverlayContext);
}

export { CalcsOverlayContext, useCalcsOverlays };
