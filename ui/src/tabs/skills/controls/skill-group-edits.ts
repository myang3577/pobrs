// Edits of the skill group list and of the Gem Options of the Skills tab.

import type { BuildView, IpcClient } from "../../../backend/types";
import type { GemOptions, SkillGroupPaste } from "../../../backend/types/gems";

/** Edits of the skill group list and of the Gem Options. */
interface SkillGroupEdits {
  readonly handleMoveSkillGroup: (fromIndex: number, toIndex: number) => Promise<boolean>;
  readonly handleOptimiseSockets: (groupIndex: number) => Promise<boolean>;
  readonly handlePasteSkillGroup: (paste: SkillGroupPaste) => Promise<boolean>;
  readonly handleRemoveAllSkillGroups: () => Promise<boolean>;
  readonly handleSetGemOptions: (options: GemOptions) => Promise<boolean>;
}

/** Runs an edit of the build. */
type EditRunner = (action: () => Promise<BuildView>) => Promise<boolean>;

function createSkillGroupEdits(
  client: Pick<
    IpcClient,
    | "moveSkillGroup"
    | "optimiseSockets"
    | "pasteSkillGroup"
    | "removeAllSkillGroups"
    | "setGemOptions"
  >,
  edit: EditRunner,
): SkillGroupEdits {
  return {
    handleMoveSkillGroup: async (from, to) => edit(async () => client.moveSkillGroup(from, to)),
    handleOptimiseSockets: async (groupIndex) =>
      edit(async () => client.optimiseSockets(groupIndex)),
    handlePasteSkillGroup: async (paste) => edit(async () => client.pasteSkillGroup(paste)),
    handleRemoveAllSkillGroups: async () => edit(async () => client.removeAllSkillGroups()),
    handleSetGemOptions: async (options) => edit(async () => client.setGemOptions(options)),
  };
}

export { createSkillGroupEdits };
export type { SkillGroupEdits };
