// Context for Calcs section pop-out overlays rendered across all build tabs.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { CalcSectionView, CalcsSkillTarget } from "../../../../backend/types";
import { createContext, useContext } from "react";

interface CalcsOverlayActions {
  /** IDs of sections currently popped out into floating overlays. */
  readonly poppedOutIds: ReadonlySet<string>;
  /** Shared collapse overrides keyed by `collapseOverrideKey(sectionId, subsectionId)`. */
  readonly collapseOverrides: Readonly<Record<string, boolean>>;
  /** Updates a subsection's collapsed override shared between grid cards and overlays. */
  readonly setSubSectionCollapsed: (
    sectionId: string,
    subsectionId: string,
    collapsed: boolean,
  ) => void;
  /** Pops a section out of the Calcs grid into a floating draggable overlay at `rect`. */
  readonly openOverlay: (section: CalcSectionView, rect: DOMRect, target: CalcsSkillTarget) => void;
  /** Pushes the latest Calcs sections and target so overlays stay in sync. */
  readonly syncCalcsSnapshot: (
    sections: readonly CalcSectionView[],
    target: CalcsSkillTarget,
  ) => void;
}

const EMPTY_IDS: ReadonlySet<string> = new Set();
const EMPTY_OVERRIDES: Readonly<Record<string, boolean>> = {};

function collapseOverrideKey(sectionId: string, subsectionId: string): string {
  return `${sectionId}\0${subsectionId}`;
}

function noop(): void {
  // Default context action when rendered without a provider.
}

const DEFAULT_ACTIONS: CalcsOverlayActions = {
  collapseOverrides: EMPTY_OVERRIDES,
  openOverlay: noop,
  poppedOutIds: EMPTY_IDS,
  setSubSectionCollapsed: noop,
  syncCalcsSnapshot: noop,
};

const CalcsOverlayContext = createContext<CalcsOverlayActions>(DEFAULT_ACTIONS);

function useCalcsOverlays(): CalcsOverlayActions {
  return useContext(CalcsOverlayContext);
}

export { CalcsOverlayContext, collapseOverrideKey, useCalcsOverlays };
