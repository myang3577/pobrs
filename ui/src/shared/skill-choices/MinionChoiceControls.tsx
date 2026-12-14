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
  /** Whether the lists show their labels. */
  readonly showLabels: boolean;
  readonly onChange: (update: SkillChoicesUpdate) => Promise<boolean>;
  /** Opens a monster library. Without it, the library buttons do not show. */
  readonly onOpenLibrary?: ((library: MonsterLibrary) => void) | undefined;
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

/** The minions. Upstream names an empty list `<No spectres in build>` for every skill. */
function minionOptions(minion: MinionChoices): readonly { value: string; label: string }[] {
  if (minion.options.length === 0) {
    return [{ label: "<No spectres in build>", value: "" }];
  }
  return minion.options.map(({ id, name }) => ({ label: name, value: id }));
}

function minionLabel({ source }: MinionChoices): string {
  if (source === "item_sets") {
    return "Item Set";
  }
  return "Minion";
}

/**
 * The minion with its library button on the same row, the minion skill, and the stat set of the
 * minion skill, as upstream `Build.lua`. A list of one option shows disabled.
 */
function MinionChoiceControls({
  minion,
  name,
  showLabels,
  onChange,
  onOpenLibrary,
}: MinionChoiceControlsProps): JSX.Element {
  const library = libraryOf(minion);
  const hasSkills = minion.skills.length > 0;
  return (
    <>
      <div className="minion-choice-row">
        <HeaderSelect
          label={minionLabel(minion)}
          hideLabel={!showLabels}
          ariaLabel={`${name} minion`}
          disabled={minion.options.length <= 1}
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
      </div>
      {hasSkills && (
        <HeaderSelect
          label="Minion Skill"
          hideLabel={!showLabels}
          ariaLabel={`${name} minion skill`}
          disabled={minion.skills.length <= 1}
          value={String(minion.skill)}
          options={numberedOptions(minion.skills)}
          onChange={(value) => {
            void onChange({ minion_skill: Number(value) });
          }}
        />
      )}
      {hasSkills && minion.stat_sets.length > 0 && (
        <HeaderSelect
          label="Minion Stat Set"
          hideLabel={!showLabels}
          ariaLabel={`${name} minion stat set`}
          disabled={minion.stat_sets.length <= 1}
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
