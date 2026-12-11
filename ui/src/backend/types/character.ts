// Inputs of the commands that edit the character of a build.

import type { BuildView } from "./index";

/** Parameters for `setBuildHeader`. */
interface SetBuildHeaderInput {
  /** `null`: the level follows the allocated points. */
  readonly level: number | null;
  readonly className: string;
  readonly ascendancyName: string | null;
  readonly bandit: string | null;
}

/** Parameters for `setCharacterChoices`. Omitted fields stay unchanged; `"None"` or `""` clears. */
interface SetCharacterChoicesInput {
  readonly bandit?: string;
  readonly pantheonMajor?: string;
  readonly pantheonMinor?: string;
}

/** Parameters for `changeClass`. */
interface ClassChangeInput {
  readonly className: string;
  readonly ascendancyName: string | null;
  /** Whether to first allocate a path that keeps the allocated nodes linked. */
  readonly connect: boolean;
  /** Ascendancy node to allocate afterwards. */
  readonly nodeId: number | null;
}

/** The commands that edit the character. Each one returns the updated build view. */
interface CharacterCommands {
  setBuildHeader: (input: SetBuildHeaderInput) => Promise<BuildView>;
  /** Sets the `PoE` 1 bandit and pantheon gods in one undoable edit. */
  setCharacterChoices: (input: SetCharacterChoicesInput) => Promise<BuildView>;
  changeClass: (input: ClassChangeInput) => Promise<BuildView>;
  /**
   * Selects a `PoE` 1 bloodline by ID, or none for `0`. Allocates the bloodline node `nodeId`
   * afterwards.
   */
  setSecondaryAscendancy: (id: number, nodeId: number | null) => Promise<BuildView>;
}

export type { CharacterCommands, ClassChangeInput, SetBuildHeaderInput, SetCharacterChoicesInput };
