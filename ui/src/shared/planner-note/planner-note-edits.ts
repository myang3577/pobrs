// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, IpcClient } from "../../backend/types";
import type { PlannerNote, PlannerNoteTarget } from "../../backend/types/build-files";

/** Edits of the notes and the setting that the build planner file of `PoE` 2 reads. */
interface PlannerNoteBuildEdits {
  /** The note of a gem, an item slot, or a node for the build planner. Changes nothing. */
  readonly readBuildPlannerNote: (target: PlannerNoteTarget) => Promise<PlannerNote>;
  readonly handleSetBuildPlannerNote: (target: PlannerNoteTarget, note: string) => Promise<boolean>;
  readonly handleSetBuildPlannerGeneratedItemText: (on: boolean) => Promise<boolean>;
}

/** The edits, which `edit` runs as the other edits of the build. */
function createPlannerNoteEdits(
  client: IpcClient,
  edit: (action: () => Promise<BuildView>) => Promise<boolean>,
): PlannerNoteBuildEdits {
  return {
    handleSetBuildPlannerGeneratedItemText: async (on) =>
      edit(async () => client.setBuildPlannerGeneratedItemText(on)),
    handleSetBuildPlannerNote: async (target, note) =>
      edit(async () => client.setBuildPlannerNote(target, note)),
    readBuildPlannerNote: async (target) => client.buildPlannerNote(target),
  };
}

export { createPlannerNoteEdits };
export type { PlannerNoteBuildEdits };
