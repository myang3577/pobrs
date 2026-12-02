// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// BuildView exposes null when no choice is selected.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { BuildView, SetCharacterChoicesInput } from "../../backend/types";
import { POE1_BANDIT_CHOICES, POE1_MAJOR_GODS, POE1_MINOR_GODS } from "../../header/game-metadata";
import type { ChoiceOption } from "../../header/game-metadata";
import { ChoiceSelect } from "./ChoiceSelect";
import type { JSX } from "react";

interface CharacterChoicesProps {
  readonly build: BuildView;
  readonly onChange: (input: SetCharacterChoicesInput) => Promise<boolean>;
}

/** The saved value if it is a known choice. Anything else shows as "None". */
function knownValue(saved: string | null, options: readonly ChoiceOption[]): string {
  if (saved !== null && options.some((option) => option.value === saved)) {
    return saved;
  }
  return "None";
}

/** Bandit quest reward and pantheon gods of a PoE 1 build. */
function CharacterChoices({ build, onChange }: CharacterChoicesProps): JSX.Element {
  const bandit = knownValue(build.bandit, POE1_BANDIT_CHOICES);
  const major = knownValue(build.pantheon_major, POE1_MAJOR_GODS);
  const minor = knownValue(build.pantheon_minor, POE1_MINOR_GODS);
  return (
    <fieldset className="config-group">
      <legend>Bandit &amp; Pantheon</legend>
      <ChoiceSelect
        label="Bandit quest"
        options={POE1_BANDIT_CHOICES}
        value={bandit}
        onChange={(next) => {
          void onChange({ bandit: next });
        }}
      />
      <ChoiceSelect
        label="Major God"
        options={POE1_MAJOR_GODS}
        value={major}
        onChange={(next) => {
          void onChange({ pantheonMajor: next });
        }}
      />
      <ChoiceSelect
        label="Minor God"
        options={POE1_MINOR_GODS}
        value={minor}
        onChange={(next) => {
          void onChange({ pantheonMinor: next });
        }}
      />
    </fieldset>
  );
}

export { CharacterChoices };
