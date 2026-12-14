// Hook options contain functions and BuildView objects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, CalcsSkillTarget } from "../../backend/types";
import type { CellInteraction, SectionCollapse } from "./sections/cell-interaction";
import { useCalcsOverlaySync, useOpenCell } from "./use-calcs-cell";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { CalcsOptionValues } from "./sections/calcs-options";
import type { CalcsTabProps } from "../CalcsTab";
import { DEFAULT_OPTIONS } from "./sections/calcs-options";
import { useCalcsInspect } from "./inspect/use-calcs-inspect";
import { useStatBreakdown } from "./use-stat-breakdown";

interface CalcsTabController {
  readonly breakdown: ReturnType<typeof useStatBreakdown>;
  readonly cells: CellInteraction;
  readonly activeCell: string | undefined;
  readonly pinnedCell: string | undefined;
  readonly anchorElement: HTMLElement | undefined;
  readonly handleDismissCell: () => void;
  readonly groupIndex: number;
  readonly skillSelectCollapsed: boolean;
  readonly poppedOutIds: ReadonlySet<string>;
  readonly handlePopOut: (sectionId: string, rect: DOMRect) => void;
  /** Keeps the collapsed state of a sub-section in the build. */
  readonly handleCollapse: SectionCollapse;
  readonly inspected: ReturnType<typeof useCalcsInspect>;
  readonly options: CalcsOptionValues;
  readonly handleChangeOptions: (options: CalcsOptionValues) => void;
}

const NUMBER_OFFSET = 1;
const FIRST_INDEX = 0;

/** The options of the build, as it was saved. */
function savedOptions(build: BuildView | undefined): CalcsOptionValues {
  const calcs = build?.view_state.calcs;
  if (calcs === undefined) {
    return DEFAULT_OPTIONS;
  }
  return { mode: calcs.buff_mode, showMinion: calcs.show_minion };
}

/** Clamps a 1-based group number into a 0-based index of `build.skills`. */
function clampedGroupIndex(build: BuildView | undefined, oneBased: number | undefined): number {
  const count = build?.skills.length ?? FIRST_INDEX;
  if (count === FIRST_INDEX) {
    return FIRST_INDEX;
  }
  const number = oneBased ?? NUMBER_OFFSET;
  return Math.min(Math.max(number - NUMBER_OFFSET, FIRST_INDEX), count - NUMBER_OFFSET);
}

/** Concrete target group for the Calcs tab, matching upstream `skill_number` (default group 1). */
function targetFromGroup(
  build: BuildView | undefined,
  oneBased: number | undefined,
): CalcsSkillTarget | undefined {
  if (build === undefined || build.skills.length === FIRST_INDEX) {
    return undefined;
  }
  return { group_index: clampedGroupIndex(build, oneBased) };
}

/** The 1-based group that the tab shows. */
function groupNumberOf(
  build: BuildView | undefined,
  skill: CalcsSkillTarget | undefined,
): number | undefined {
  if (build === undefined) {
    return undefined;
  }
  if (skill?.group_index !== undefined) {
    return skill.group_index + NUMBER_OFFSET;
  }
  return build.view_state.calcs.skill_number;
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
  const handleChangeOptions = useCallback(
    (options: CalcsOptionValues) => {
      setStored({ options, resetCount });
    },
    [resetCount],
  );
  if (stored.resetCount !== resetCount) {
    return [DEFAULT_OPTIONS, handleChangeOptions];
  }
  return [stored.options, handleChangeOptions];
}

/** The skill and the mode of the stats that the tab shows. */
function statTarget(
  target: CalcsSkillTarget | undefined,
  { mode }: CalcsOptionValues,
  isMainDefault: boolean,
): CalcsSkillTarget | undefined {
  if (mode === DEFAULT_OPTIONS.mode && isMainDefault) {
    return undefined;
  }
  if (mode === DEFAULT_OPTIONS.mode) {
    return target;
  }
  if (isMainDefault) {
    return { mode };
  }
  return { ...target, mode };
}

function useCollapseState(
  build: BuildView | undefined,
  onSetViewState: CalcsTabProps["onSetViewState"],
): {
  readonly handleCollapse: SectionCollapse;
  readonly skillSelectCollapsed: boolean;
} {
  const [override, setOverride] = useState<boolean>();
  const handleCollapse = useCallback(
    (id: string, subsection: string, collapsed: boolean) => {
      if (id === "SkillSelect" && subsection === "ViewSkillDetails") {
        setOverride(collapsed);
      }
      onSetViewState?.({ collapsed, id, kind: "calcs_section", subsection });
    },
    [onSetViewState],
  );
  return {
    handleCollapse,
    skillSelectCollapsed: override ?? build?.view_state.calcs.skill_select_collapsed ?? false,
  };
}

function concreteSkillTarget(
  build: BuildView | undefined,
  groupIndex: number,
): CalcsSkillTarget | undefined {
  if (build === undefined || build.skills.length === FIRST_INDEX) {
    return undefined;
  }
  return { group_index: groupIndex };
}

/**
 * The state of the Calcs tab. Always selects a concrete socket group (starting at saved
 * `skill_number`, default 1) and manages cell hover/pin breakdowns and collapse persistence.
 */
function useCalcsTab(props: CalcsTabProps): CalcsTabController {
  const [options, handleChangeOptions] = useOptions(
    props.targetResetCount,
    savedOptions(props.build),
  );
  const openCell = useOpenCell(props.selectedStat, props.onSelectedStatChange);
  const inspected = useCalcsInspect({
    ...props,
    cell: openCell.activeCell,
    fallbackTarget: useMemo(
      () => targetFromGroup(props.build, props.build?.main_socket_group),
      [props.build],
    ),
    initialTarget: useMemo(
      () => targetFromGroup(props.build, props.build?.view_state.calcs.skill_number),
      [props.build],
    ),
    options,
  });

  const groupIndex =
    inspected.target?.group_index ?? clampedGroupIndex(props.build, props.build?.main_socket_group);
  const concreteTarget = useMemo(
    () => concreteSkillTarget(props.build, groupIndex),
    [groupIndex, props.build],
  );
  useSaveCalcsSkill({
    build: props.build,
    onSetViewState: props.onSetViewState,
    options,
    skill: concreteTarget,
  });

  const collapse = useCollapseState(props.build, props.onSetViewState);
  const overlays = useCalcsOverlaySync(inspected.sections, concreteTarget, options);
  const target = useMemo(
    () =>
      statTarget(
        concreteTarget,
        options,
        props.build !== undefined && groupIndex + NUMBER_OFFSET === props.build.main_socket_group,
      ),
    [concreteTarget, groupIndex, options, props.build],
  );

  return {
    ...openCell,
    ...collapse,
    ...overlays,
    breakdown: useStatBreakdown({ ...props, target }),
    groupIndex,
    handleChangeOptions,
    inspected,
    options,
  };
}

export { savedOptions, targetFromGroup, useCalcsTab };
