// The calculation of one build of the Calcs comparison: its skill, mode, and minion choice.

// The IPC edit takes null for "keep the active skill".
/* oxlint-disable unicorn/no-null */

import type {
  BuildView,
  CalcsInspectView,
  CalcsSkillTarget,
  ComparedEdit,
} from "../../../backend/types";
import { useMemo, useState } from "react";
import type { CalcsOptionValues } from "../../calcs/sections/calcs-options";
import type { CalcsSkillChoicesInput } from "../../../backend/types/calcs";
import { DEFAULT_OPTIONS } from "../../calcs/sections/calcs-options";
import { queryTarget } from "../../calcs/inspect/inspect-target";
import { useCalcsInspect } from "../../calcs/inspect/use-calcs-inspect";

type InspectCalcs = (target: CalcsSkillTarget, cell?: string) => Promise<CalcsInspectView>;

interface SideCalcs {
  readonly inspected: ReturnType<typeof useCalcsInspect>;
  readonly options: CalcsOptionValues;
  readonly setOptions: (options: CalcsOptionValues) => void;
  /** The skill, the mode, and the actor of the calculation. */
  readonly query: CalcsSkillTarget;
  readonly revision: number;
}

/** The build of a side, its revision, and the query of its Calcs. */
interface SideRequest {
  readonly build: BuildView;
  readonly revision: number;
  readonly inspectCalcs: InspectCalcs;
}

/**
 * Calculates `build` with the skill and the options that the side selects. `cell` is the cell
 * whose breakdown shows.
 */
function useSideCalcs(
  { build, inspectCalcs, revision }: SideRequest,
  cell: string | undefined,
): SideCalcs {
  const [options, setOptions] = useState(DEFAULT_OPTIONS);
  const inspected = useCalcsInspect({
    build,
    buildRevision: revision,
    cell,
    inspectCalcs,
    options,
  });
  const query = useMemo(() => queryTarget(inspected.target, options), [inspected.target, options]);
  return { inspected, options, query, revision, setOptions };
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
