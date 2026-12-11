import type { BuildView, IpcClient } from "../../backend/types";
import type { MonsterLibrary, SkillChoicesUpdate } from "../../backend/types/skill-choices";
import type { CalcsSkillChoicesInput } from "../../backend/types/calcs";

/** Edits of the choices about skills and of the monster libraries. */
interface SkillChoiceEdits {
  readonly handleSetMonsterLibrary: (
    library: MonsterLibrary,
    ids: readonly string[],
  ) => Promise<boolean>;
  readonly handleUpdateCalcsSkillChoices: (input: CalcsSkillChoicesInput) => Promise<boolean>;
  readonly handleUpdateMainSkillChoices: (choices: SkillChoicesUpdate) => Promise<boolean>;
}

/** Runs the edits with `edit`. */
function createSkillChoiceEdits(
  client: Pick<
    IpcClient,
    "setMonsterLibrary" | "updateCalcsSkillChoices" | "updateMainSkillChoices"
  >,
  edit: (action: () => Promise<BuildView>) => Promise<boolean>,
): SkillChoiceEdits {
  return {
    handleSetMonsterLibrary: async (library, ids) =>
      edit(async () => client.setMonsterLibrary(library, ids)),
    handleUpdateCalcsSkillChoices: async (input) =>
      edit(async () => client.updateCalcsSkillChoices(input)),
    handleUpdateMainSkillChoices: async (choices) =>
      edit(async () => client.updateMainSkillChoices(choices)),
  };
}

export { createSkillChoiceEdits };
export type { SkillChoiceEdits };
