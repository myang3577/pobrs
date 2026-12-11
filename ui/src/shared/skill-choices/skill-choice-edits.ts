import type { BuildView, IpcClient } from "../../backend/types";
import type { MonsterLibrary, SkillChoicesUpdate } from "../../backend/types/skill-choices";

/** Edits of the choices of the main skill and of the monster libraries. */
interface SkillChoiceEdits {
  readonly handleSetMonsterLibrary: (
    library: MonsterLibrary,
    ids: readonly string[],
  ) => Promise<boolean>;
  readonly handleUpdateMainSkillChoices: (choices: SkillChoicesUpdate) => Promise<boolean>;
}

/** Runs the edits with `edit`. */
function createSkillChoiceEdits(
  client: Pick<IpcClient, "setMonsterLibrary" | "updateMainSkillChoices">,
  edit: (action: () => Promise<BuildView>) => Promise<boolean>,
): SkillChoiceEdits {
  return {
    handleSetMonsterLibrary: async (library, ids) =>
      edit(async () => client.setMonsterLibrary(library, ids)),
    handleUpdateMainSkillChoices: async (choices) =>
      edit(async () => client.updateMainSkillChoices(choices)),
  };
}

export { createSkillChoiceEdits };
export type { SkillChoiceEdits };
