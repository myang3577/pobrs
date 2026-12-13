// Hook options contain functions and BuildView objects.

import type { BuildView, CalcsSkillTarget } from "../../backend/types";
import type { CellSelection, SectionCollapse } from "./sections/CalcSectionCard";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { CalcsOptionValues } from "./sections/calcs-options";
import type { CalcsTabProps } from "../CalcsTab";
import { DEFAULT_OPTIONS } from "./sections/calcs-options";
import { useCalcsInspect } from "./inspect/use-calcs-inspect";
import { useStatBreakdown } from "./use-stat-breakdown";

interface CalcsTabController {
  readonly breakdown: ReturnType<typeof useStatBreakdown>;
  readonly cells: CellSelection;
  readonly closeCell: () => void;
  /** Keeps the collapsed state of a sub-section in the build. */
  readonly handleCollapse: SectionCollapse;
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

/** The options of the build, as it was saved. */
function savedOptions(build: BuildView | undefined): CalcsOptionValues {
  const calcs = build?.view_state.calcs;
  if (calcs === undefined) {
    return DEFAULT_OPTIONS;
  }
  return { mode: calcs.buff_mode, showMinion: calcs.show_minion };
}

/** The difference of a 0-based group index and the 1-based group number of the build. */
const NUMBER_OFFSET = 1;

/** The group that the saved Calcs tab shows, when it is not the main group. */
function savedTarget(build: BuildView | undefined): CalcsSkillTarget | undefined {
  const calcs = build?.view_state.calcs;
  if (build === undefined || calcs === undefined) {
    return undefined;
  }
  const groupIndex = calcs.skill_number - NUMBER_OFFSET;
  if (calcs.skill_number === build.main_socket_group || build.skills[groupIndex] === undefined) {
    return undefined;
  }
  return { group_index: groupIndex };
}

/** The 1-based group that the tab shows. The main skill is the main group of the build. */
function groupNumberOf(
  build: BuildView | undefined,
  skill: CalcsSkillTarget | undefined,
): number | undefined {
  if (skill?.group_index === undefined) {
    return build?.main_socket_group;
  }
  return skill.group_index + NUMBER_OFFSET;
}

interface SavedCalcsInput {
  readonly build: BuildView | undefined;
  readonly skill: CalcsSkillTarget | undefined;
  readonly options: CalcsOptionValues;
  readonly onSetViewState: CalcsTabProps["onSetViewState"];
}

/** Keeps the skill and the options of the tab in the build, so that a save writes them. */
function useSaveCalcsSkill({ build, skill, options, onSetViewState }: SavedCalcsInput): void {
  const saved = build?.view_state.calcs;
  const groupNumber = groupNumberOf(build, skill);
  // The last state that the tab sent, until the build has it.
  const sentRef = useRef("");
  useEffect(() => {
    if (saved === undefined || groupNumber === undefined) {
      return;
    }
    const next = {
      buff_mode: options.mode,
      show_minion: options.showMinion,
      skill_number: groupNumber,
    };
    const same =
      next.skill_number === saved.skill_number &&
      next.buff_mode === saved.buff_mode &&
      next.show_minion === saved.show_minion;
    const key = JSON.stringify(next);
    if (!same && key !== sentRef.current) {
      sentRef.current = key;
      onSetViewState?.({ kind: "calcs_skill", ...next });
    }
  }, [groupNumber, onSetViewState, options.mode, options.showMinion, saved]);
}

/** The options of the tab. A stat that the sidebar opens resets them. */
function useOptions(
  resetCount: number | undefined,
  initial: CalcsOptionValues,
): readonly [CalcsOptionValues, (options: CalcsOptionValues) => void] {
  const [stored, setStored] = useState({ options: initial, resetCount });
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
  const [options, setOptions] = useOptions(props.targetResetCount, savedOptions(props.build));
  const { cells, closeCell } = useOpenCell(props);
  const inspected = useCalcsInspect({
    ...props,
    cell: cells.selectedCell,
    initialTarget: savedTarget(props.build),
    options,
  });
  const { target: skill } = inspected;
  useSaveCalcsSkill({ build: props.build, onSetViewState: props.onSetViewState, options, skill });
  const { onSetViewState } = props;
  const handleCollapse = useCallback(
    (id: string, subsection: string, collapsed: boolean) => {
      onSetViewState?.({ collapsed, id, kind: "calcs_section", subsection });
    },
    [onSetViewState],
  );
  const target = useMemo(() => statTarget(skill, options), [skill, options]);
  const breakdown = useStatBreakdown({ ...props, target });
  return { breakdown, cells, closeCell, handleCollapse, inspected, options, setOptions };
}

export { useCalcsTab };
