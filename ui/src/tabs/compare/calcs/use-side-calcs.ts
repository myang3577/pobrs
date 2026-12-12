// The calculation of one build of the Calcs comparison: its skill, mode, and minion choice.

// The IPC edit takes null for "keep the active skill".
/* oxlint-disable unicorn/no-null */

import type {
  BuildView,
  CalcsInspectView,
  CalcsSkillTarget,
  ComparedEdit,
} from "../../../backend/types";
import type { CalcsOptionValues } from "../../calcs/sections/calcs-options";
import type { CalcsSkillChoicesInput } from "../../../backend/types/calcs";
import { DEFAULT_OPTIONS } from "../../calcs/sections/calcs-options";
import { useCalcsInspect } from "../../calcs/inspect/use-calcs-inspect";
import { useState } from "react";

type InspectCalcs = (target: CalcsSkillTarget, cell?: string) => Promise<CalcsInspectView>;

interface SideCalcs {
  readonly inspected: ReturnType<typeof useCalcsInspect>;
  readonly options: CalcsOptionValues;
  readonly setOptions: (options: CalcsOptionValues) => void;
}

/** Calculates `build` with the skill and the options that the side selects. */
function useSideCalcs(build: BuildView, revision: number, inspectCalcs: InspectCalcs): SideCalcs {
  const [options, setOptions] = useState(DEFAULT_OPTIONS);
  const inspected = useCalcsInspect({
    build,
    buildRevision: revision,
    cell: undefined,
    inspectCalcs,
    options,
  });
  return { inspected, options, setOptions };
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
