// Inputs of the commands that edit the character of a build.

/** Parameters for `setBuildHeader`. */
interface SetBuildHeaderInput {
  readonly level: number;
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

export type { SetBuildHeaderInput, SetCharacterChoicesInput };
