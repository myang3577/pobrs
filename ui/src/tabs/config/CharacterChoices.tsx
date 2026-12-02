// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// The backend uses null for a cleared choice.
/* oxlint-disable unicorn/no-null */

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

function nullableChoice(value: string): string | null {
  if (value === "None") {
    return null;
  }
  return value;
}

/** Bandit quest reward and pantheon gods of a PoE 1 build. */
function CharacterChoices({ build, onChange }: CharacterChoicesProps): JSX.Element {
  const bandit = knownValue(build.bandit, POE1_BANDIT_CHOICES);
  const major = knownValue(build.pantheon_major, POE1_MAJOR_GODS);
  const minor = knownValue(build.pantheon_minor, POE1_MINOR_GODS);
  function update(change: Partial<Record<"bandit" | "major" | "minor", string>>): void {
    const next = { bandit, major, minor, ...change };
    void onChange({
      bandit: nullableChoice(next.bandit),
      pantheonMajor: nullableChoice(next.major),
      pantheonMinor: nullableChoice(next.minor),
    });
  }
  return (
    <fieldset className="config-group">
      <legend>Bandit &amp; Pantheon</legend>
      <ChoiceSelect
        label="Bandit quest"
        options={POE1_BANDIT_CHOICES}
        value={bandit}
        onChange={(next) => {
          update({ bandit: next });
        }}
      />
      <ChoiceSelect
        label="Major God"
        options={POE1_MAJOR_GODS}
        value={major}
        onChange={(next) => {
          update({ major: next });
        }}
      />
      <ChoiceSelect
        label="Minor God"
        options={POE1_MINOR_GODS}
        value={minor}
        onChange={(next) => {
          update({ minor: next });
        }}
      />
    </fieldset>
  );
}

export { CharacterChoices };
