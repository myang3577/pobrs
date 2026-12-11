// Hook options contain functions and BuildView objects.

import { useCallback, useMemo, useState } from "react";
import type { CalcsOptionValues } from "./sections/calcs-options";
import type { CalcsTabProps } from "../CalcsTab";
import type { CellSelection } from "./sections/CalcSectionCard";
import { DEFAULT_OPTIONS } from "./sections/calcs-options";
import { useCalcsInspect } from "./inspect/use-calcs-inspect";
import { useStatBreakdown } from "./use-stat-breakdown";

interface CalcsTabController {
  readonly breakdown: ReturnType<typeof useStatBreakdown>;
  readonly cells: CellSelection;
  readonly closeCell: () => void;
  readonly inspected: ReturnType<typeof useCalcsInspect>;
  readonly options: CalcsOptionValues;
  readonly setOptions: (options: CalcsOptionValues) => void;
}

interface OpenCell {
  readonly cells: CellSelection;
  readonly closeCell: () => void;
}

/** The cell whose breakdown is open. The breakdown of a stat closes it. */
function useOpenCell({
  selectedStat,
  onSelectedStatChange,
}: Pick<CalcsTabProps, "onSelectedStatChange" | "selectedStat">): OpenCell {
  const [stored, setStored] = useState<string>();
  let selectedCell = stored;
  if (selectedStat !== undefined) {
    selectedCell = undefined;
  }
  const closeCell = useCallback(() => {
    setStored(undefined);
  }, []);
  const onSelectCell = useCallback(
    (cell: string) => {
      onSelectedStatChange();
      if (cell === selectedCell) {
        setStored(undefined);
      } else {
        setStored(cell);
      }
    },
    [onSelectedStatChange, selectedCell],
  );
  const cells = useMemo(() => ({ onSelectCell, selectedCell }), [onSelectCell, selectedCell]);
  return { cells, closeCell };
}

/**
 * The state of the Calcs tab. One breakdown is open at a time: that of a cell, or that of a stat
 * of the sidebar or the inspector.
 */
function useCalcsTab(props: CalcsTabProps): CalcsTabController {
  const [options, setOptions] = useState<CalcsOptionValues>(DEFAULT_OPTIONS);
  const { cells, closeCell } = useOpenCell(props);
  const inspected = useCalcsInspect({ ...props, cell: cells.selectedCell, options });
  const breakdown = useStatBreakdown({ ...props, target: inspected.target });
  return { breakdown, cells, closeCell, inspected, options, setOptions };
}

export { useCalcsTab };
