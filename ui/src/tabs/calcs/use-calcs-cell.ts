// Hook options contain functions and DOM element references.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  CalcSectionView,
  CalcsInspectView,
  CalcsSkillTarget,
  CellBreakdown,
} from "../../backend/types";
import { useCallback, useEffect, useMemo, useState } from "react";
import type { CalcsOptionValues } from "./sections/calcs-options";
import type { CellInteraction } from "./sections/cell-interaction";
import { queryTarget } from "./inspect/inspect-target";
import { useCalcsOverlays } from "./sections/overlays/calcs-overlays-context";

interface OpenCellState {
  readonly cells: CellInteraction;
  readonly activeCell: string | undefined;
  readonly pinnedCell: string | undefined;
  readonly anchorElement: HTMLElement | undefined;
  readonly handleDismissCell: () => void;
}

function resolveCellFocus(
  selectedStat: string | undefined,
  pinned: string | undefined,
  hovered: string | undefined,
): { readonly pinnedCell: string | undefined; readonly hoveredCell: string | undefined } {
  if (selectedStat !== undefined) {
    return { hoveredCell: undefined, pinnedCell: undefined };
  }
  if (pinned !== undefined) {
    return { hoveredCell: undefined, pinnedCell: pinned };
  }
  return { hoveredCell: hovered, pinnedCell: undefined };
}

/** Hover preview + click-to-pin state for Calcs cells. A sidebar stat breakdown clears it. */
function useOpenCell(
  selectedStat: string | undefined,
  onSelectedStatChange: (stat?: string) => void,
): OpenCellState {
  const [pinned, setPinned] = useState<string>();
  const [hovered, setHovered] = useState<string>();
  const [anchorElement, setAnchorElement] = useState<HTMLElement>();
  const { hoveredCell, pinnedCell } = resolveCellFocus(selectedStat, pinned, hovered);

  const handleDismissCell = useCallback(() => {
    setPinned(undefined);
    setHovered(undefined);
    setAnchorElement(undefined);
  }, []);

  const onHoverCell = useCallback(
    (cell?: string, anchor?: HTMLElement) => {
      if (pinnedCell !== undefined) {
        return;
      }
      setHovered(cell);
      if (anchor !== undefined) {
        setAnchorElement(anchor);
      }
    },
    [pinnedCell],
  );

  const onClickCell = useCallback(
    (cell: string, anchor: HTMLElement) => {
      onSelectedStatChange();
      if (cell === pinnedCell) {
        handleDismissCell();
        return;
      }
      setPinned(cell);
      setHovered(undefined);
      setAnchorElement(anchor);
    },
    [handleDismissCell, onSelectedStatChange, pinnedCell],
  );

  const cells = useMemo<CellInteraction>(
    () => ({ hoveredCell, onClickCell, onHoverCell, pinnedCell }),
    [hoveredCell, onClickCell, onHoverCell, pinnedCell],
  );

  return {
    activeCell: pinnedCell ?? hoveredCell,
    anchorElement,
    cells,
    handleDismissCell,
    pinnedCell,
  };
}

/** Keeps popped-out Calcs section overlays synchronized with the active tab snapshot. */
function useCalcsOverlaySync(
  sections: readonly CalcSectionView[],
  concreteTarget: CalcsSkillTarget | undefined,
  options: CalcsOptionValues,
): {
  readonly poppedOutIds: ReadonlySet<string>;
  readonly handlePopOut: (sectionId: string, rect: DOMRect) => void;
} {
  const { openOverlay, poppedOutIds, syncCalcsSnapshot } = useCalcsOverlays();
  const currentQueryTarget = useMemo(
    () => queryTarget(concreteTarget, options),
    [concreteTarget, options],
  );
  useEffect(() => {
    syncCalcsSnapshot(sections, currentQueryTarget);
  }, [currentQueryTarget, sections, syncCalcsSnapshot]);
  const handlePopOut = useCallback(
    (sectionId: string, rect: DOMRect) => {
      const targetSection = sections.find((sec) => sec.id === sectionId);
      if (targetSection !== undefined) {
        openOverlay(targetSection, rect, currentQueryTarget);
      }
    },
    [currentQueryTarget, openOverlay, sections],
  );
  return { handlePopOut, poppedOutIds };
}

interface CellBreakdownQuery {
  readonly key: string;
  readonly target: CalcsSkillTarget;
  readonly cell: string;
}

interface LoadedCell {
  readonly key: string;
  readonly breakdown: CellBreakdown | undefined;
}

async function fetchCellBreakdown(
  inspectCalcs: (target: CalcsSkillTarget, cell?: string) => Promise<CalcsInspectView>,
  query: CellBreakdownQuery,
): Promise<LoadedCell> {
  try {
    const view = await inspectCalcs(query.target, query.cell);
    return { breakdown: view.cell_breakdown, key: query.key };
  } catch {
    return { breakdown: undefined, key: query.key };
  }
}

/** Fetches only the active cell's breakdown without disturbing the sections snapshot. */
function useCellBreakdownFetch(
  query: CellBreakdownQuery | undefined,
  inspectCalcs: (target: CalcsSkillTarget, cell?: string) => Promise<CalcsInspectView>,
): CellBreakdown | undefined {
  const [loaded, setLoaded] = useState<LoadedCell>();
  useEffect(() => {
    let current = true;
    async function load(active: CellBreakdownQuery): Promise<void> {
      const next = await fetchCellBreakdown(inspectCalcs, active);
      if (current) {
        setLoaded(next);
      }
    }
    if (query !== undefined) {
      void load(query);
    }
    return (): void => {
      current = false;
    };
  }, [inspectCalcs, query]);
  if (query === undefined || loaded?.key !== query.key) {
    return undefined;
  }
  return loaded.breakdown;
}

export { useCalcsOverlaySync, useCellBreakdownFetch, useOpenCell };
export type { CellBreakdownQuery };
