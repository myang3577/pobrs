// Hook options contain functions and BuildView objects.

import { useCallback, useMemo, useState } from "react";
import type { CalcsOptionValues } from "./sections/calcs-options";
import type { CalcsSkillTarget } from "../../backend/types";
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

/** The options of the tab. A stat that the sidebar opens resets them. */
function useOptions(
  resetCount: number | undefined,
): readonly [CalcsOptionValues, (options: CalcsOptionValues) => void] {
  const [stored, setStored] = useState({ options: DEFAULT_OPTIONS, resetCount });
  const setOptions = useCallback(
    (options: CalcsOptionValues) => {
      setStored({ options, resetCount });
    },
    [resetCount],
  );
  if (stored.resetCount !== resetCount) {
    return [DEFAULT_OPTIONS, setOptions];
  }
  return [stored.options, setOptions];
}

/** The skill and the mode of the stats that the tab shows. `undefined` is those of the sidebar. */
function statTarget(
  target: CalcsSkillTarget | undefined,
  { mode }: CalcsOptionValues,
): CalcsSkillTarget | undefined {
  if (mode === DEFAULT_OPTIONS.mode) {
    return target;
  }
  return { ...target, mode };
}

/**
 * The state of the Calcs tab. One breakdown is open at a time: that of a cell, or that of a stat
 * of the sidebar or the inspector.
 */
function useCalcsTab(props: CalcsTabProps): CalcsTabController {
  const [options, setOptions] = useOptions(props.targetResetCount);
  const { cells, closeCell } = useOpenCell(props);
  const inspected = useCalcsInspect({ ...props, cell: cells.selectedCell, options });
  const { target: skill } = inspected;
  const target = useMemo(() => statTarget(skill, options), [skill, options]);
  const breakdown = useStatBreakdown({ ...props, target });
  return { breakdown, cells, closeCell, inspected, options, setOptions };
}

export { useCalcsTab };
