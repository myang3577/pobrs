// The calculation of one build of the Calcs comparison: its skill, mode, and minion choice.

// The IPC edit takes null for "keep the active skill".
/* oxlint-disable unicorn/no-null */

import type {
  BuildView,
  CalcsInspectView,
  CalcsSkillTarget,
  ComparedEdit,
} from "../../../../backend/types";
import { savedOptions, targetFromGroup } from "../../../calcs/use-calcs-tab";
import { useCallback, useMemo } from "react";
import type { CalcsOptionValues } from "../../../calcs/sections/calcs-options";
import type { CalcsSkillChoicesInput } from "../../../../backend/types/calcs";
import { queryTarget } from "../../../calcs/inspect/inspect-target";
import { useCalcsInspect } from "../../../calcs/inspect/use-calcs-inspect";

type InspectCalcs = (target: CalcsSkillTarget, cell?: string) => Promise<CalcsInspectView>;

interface SideCalcs {
  readonly inspected: ReturnType<typeof useCalcsInspect>;
  readonly options: CalcsOptionValues;
  readonly setOptions: (options: CalcsOptionValues) => void;
  /** The skill, the mode, and the actor of the calculation. */
  readonly query: CalcsSkillTarget;
  readonly revision: number;
}

/** The build of a side, its revision, its persisted options/target, and the query of its Calcs. */
interface SideRequest {
  readonly build: BuildView;
  readonly revision: number;
  readonly inspectCalcs: InspectCalcs;
  /** The options of the side. `undefined` uses the options that the build saved. */
  readonly options: CalcsOptionValues | undefined;
  readonly setOptions: (options: CalcsOptionValues) => void;
  /** The skill of the side. `undefined` uses the group that the build saved for its Calcs tab. */
  readonly target: CalcsSkillTarget | undefined;
  readonly setTarget: (target: CalcsSkillTarget | undefined) => void;
}

/**
 * Calculates `build` with the skill and the options that the side selects. `cell` is the cell
 * whose breakdown shows. As upstream, the side starts at the socket group and the options of the
 * Calcs tab of the build, and falls back to its main socket group.
 */
function useSideCalcs(request: SideRequest, cell: string | undefined): SideCalcs {
  const { build, inspectCalcs, revision, setOptions, setTarget, target } = request;
  const saved = useMemo(() => savedOptions(build), [build]);
  const options = request.options ?? saved;
  const inspected = useCalcsInspect({
    build,
    buildRevision: revision,
    cell,
    fallbackTarget: useMemo(() => targetFromGroup(build, build.main_socket_group), [build]),
    initialTarget: target ?? targetFromGroup(build, build.view_state.calcs.skill_number),
    inspectCalcs,
    options,
  });
  const handleSetTarget = useCallback(
    (next?: CalcsSkillTarget) => {
      inspected.setTarget(next);
      setTarget(next);
    },
    [inspected, setTarget],
  );
  const persisted = useMemo(
    () => ({ ...inspected, setTarget: handleSetTarget }),
    [handleSetTarget, inspected],
  );
  const query = useMemo(() => queryTarget(inspected.target, options), [inspected.target, options]);
  return { inspected: persisted, options, query, revision, setOptions };
}

/** The edit of a compared build for a change of the Calcs choices of one of its skills. */
function comparedCalcsEdit({
  activeSkill,
  choices,
  groupIndex,
}: CalcsSkillChoicesInput): ComparedEdit {
  return {
    active_skill: activeSkill ?? null,
    choices,
    group_index: groupIndex,
    kind: "calcs_skill",
  };
}

export { comparedCalcsEdit, useSideCalcs };
export type { SideCalcs };
