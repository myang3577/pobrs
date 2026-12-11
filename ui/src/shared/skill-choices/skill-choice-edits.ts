import type { BuildView, IpcClient } from "../../backend/types";
import type { MonsterLibrary, SkillChoicesUpdate } from "../../backend/types/skill-choices";
import type { CalcsSkillChoicesInput } from "../../backend/types/calcs";

/** Edits of the choices about skills and of the monster libraries. */
interface SkillChoiceEdits {
  /** Resolves to the error message, or to `undefined` when the edit worked. */
  readonly handleSetMonsterLibrary: (
    library: MonsterLibrary,
    ids: readonly string[],
  ) => Promise<string | undefined>;
  readonly handleUpdateCalcsSkillChoices: (input: CalcsSkillChoicesInput) => Promise<boolean>;
  readonly handleUpdateMainSkillChoices: (choices: SkillChoicesUpdate) => Promise<boolean>;
}

/** Runs an edit of the build. */
interface EditRunners {
  readonly edit: (action: () => Promise<BuildView>) => Promise<boolean>;
  /** Resolves to the error message, which the caller shows. */
  readonly editWithError: (action: () => Promise<BuildView>) => Promise<string | undefined>;
}

function createSkillChoiceEdits(
  client: Pick<
    IpcClient,
    "setMonsterLibrary" | "updateCalcsSkillChoices" | "updateMainSkillChoices"
  >,
  { edit, editWithError }: EditRunners,
): SkillChoiceEdits {
  return {
    handleSetMonsterLibrary: async (library, ids) =>
      editWithError(async () => client.setMonsterLibrary(library, ids)),
    handleUpdateCalcsSkillChoices: async (input) =>
      edit(async () => client.updateCalcsSkillChoices(input)),
    handleUpdateMainSkillChoices: async (choices) =>
      edit(async () => client.updateMainSkillChoices(choices)),
  };
}

export { createSkillChoiceEdits };
export type { SkillChoiceEdits };
