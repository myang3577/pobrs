// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// One option is no choice, which reads clearer as a literal.
/* oxlint-disable eslint/no-magic-numbers */

import type {
  MinionChoices,
  MonsterLibrary,
  SkillChoicesUpdate,
} from "../../backend/types/skill-choices";
import { HeaderSelect } from "../../header/HeaderSelect";
import type { JSX } from "react";
import { numberedOptions } from "./numbered-options";

interface MinionChoiceControlsProps {
  readonly minion: MinionChoices;
  /** Start of the accessible names, for example `Main skill`. */
  readonly name: string;
  readonly onChange: (update: SkillChoicesUpdate) => Promise<boolean>;
  /** Opens a monster library. Without it, the library buttons do not show. */
  readonly onOpenLibrary?: ((library: MonsterLibrary) => void) | undefined;
  /** Hides visible labels on dropdowns while preserving accessible names. */
  readonly hideLabel?: boolean | undefined;
}

const LIBRARY_LABELS: Readonly<Record<MonsterLibrary, string>> = {
  beasts: "Manage Beasts...",
  spectres: "Manage Spectres...",
};

/** The library that the minions come from, if they come from one. */
function libraryOf({ source }: MinionChoices): MonsterLibrary | undefined {
  if (source === "beasts" || source === "spectres") {
    return source;
  }
  return undefined;
}

function minionUpdate(minion: MinionChoices, id: string): SkillChoicesUpdate {
  if (minion.source === "item_sets") {
    return { minion_item_set: Number(id) };
  }
  return { minion: id };
}

function minionOptions(minion: MinionChoices): readonly { value: string; label: string }[] {
  if (minion.options.length === 0) {
    return [{ label: "<No minions in build>", value: "" }];
  }
  return minion.options.map(({ id, name }) => ({ label: name, value: id }));
}

function minionLabel({ source }: MinionChoices): string {
  if (source === "item_sets") {
    return "Item Set";
  }
  return "Minion";
}

/** The minion, the minion skill, and the stat set of the minion skill. */
function MinionChoiceControls({
  minion,
  name,
  onChange,
  onOpenLibrary,
  hideLabel = false,
}: MinionChoiceControlsProps): JSX.Element {
  const library = libraryOf(minion);
  const label = minionLabel(minion);
  return (
    <>
      <HeaderSelect
        label={label}
        hideLabel={hideLabel}
        ariaLabel={`${name} minion`}
        value={minion.selected ?? ""}
        options={minionOptions(minion)}
        onChange={(id) => {
          void onChange(minionUpdate(minion, id));
        }}
      />
      {library !== undefined && onOpenLibrary !== undefined && (
        <button
          type="button"
          onClick={() => {
            onOpenLibrary(library);
          }}
        >
          {LIBRARY_LABELS[library]}
        </button>
      )}
      {minion.skills.length > 1 && (
        <HeaderSelect
          label="Minion Skill"
          hideLabel={hideLabel}
          ariaLabel={`${name} minion skill`}
          value={String(minion.skill)}
          options={numberedOptions(minion.skills)}
          onChange={(value) => {
            void onChange({ minion_skill: Number(value) });
          }}
        />
      )}
      {minion.stat_sets.length > 1 && (
        <HeaderSelect
          label="Minion Stat Set"
          hideLabel={hideLabel}
          ariaLabel={`${name} minion stat set`}
          value={String(minion.stat_set)}
          options={numberedOptions(minion.stat_sets)}
          onChange={(value) => {
            void onChange({ minion_stat_set: Number(value) });
          }}
        />
      )}
    </>
  );
}

export { MinionChoiceControls };
