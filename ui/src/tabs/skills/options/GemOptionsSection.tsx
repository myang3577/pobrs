// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Zero is the lowest quality, which reads clearer as a literal.
/* oxlint-disable eslint/no-magic-numbers */

// The choice list is a small local component.
/* oxlint-disable react/no-multi-comp */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import {
  DEFAULT_LEVEL_CHOICES,
  MAX_DEFAULT_GEM_QUALITY,
  SORT_FIELD_CHOICES,
  SUPPORT_TYPE_CHOICES,
} from "./gem-option-choices";
import type { Choice } from "./gem-option-choices";
import type { Game } from "../../../backend/types";
import { GemNumberField } from "../GemNumberField";
import type { GemOptions } from "../../../backend/types/gems";
import type { JSX } from "react";
import { useState } from "react";

interface GemOptionsSectionProps {
  readonly game: Game;
  readonly options: GemOptions;
  readonly onChange: (options: GemOptions) => Promise<boolean>;
}

interface ChoiceSelectProps<TValue extends string> {
  readonly label: string;
  readonly choices: readonly Choice<TValue>[];
  readonly value: TValue;
  readonly onChange: (value: TValue) => void;
}

/** A labeled list of choices. The hint of the chosen entry is the title of the list. */
function ChoiceSelect<TValue extends string>({
  label,
  choices,
  value,
  onChange,
}: ChoiceSelectProps<TValue>): JSX.Element {
  return (
    <label>
      {label}
      <select
        aria-label={label}
        title={choices.find((choice) => choice.value === value)?.description}
        value={value}
        onChange={(event) => {
          const picked = choices.find((choice) => choice.value === event.target.value);
          if (picked !== undefined) {
            onChange(picked.value);
          }
        }}
      >
        {choices.map((choice) => (
          <option key={choice.value} value={choice.value} title={choice.description}>
            {choice.label}
          </option>
        ))}
      </select>
    </label>
  );
}

/** The quality of a box text, as upstream reads it: a whole number in `0..=23`, else 0. */
function parsedQuality(text: string): number {
  const parsed = Math.trunc(Number(text));
  if (!Number.isFinite(parsed)) {
    return 0;
  }
  return Math.min(MAX_DEFAULT_GEM_QUALITY, Math.max(0, parsed));
}

/** The default quality box. It saves the clamped whole number on blur or Enter. */
function QualityField({
  quality,
  onCommit,
}: {
  readonly quality: number;
  readonly onCommit: (quality: number) => void;
}): JSX.Element {
  const [draft, setDraft] = useState(String(quality));
  return (
    <GemNumberField
      caption="Default gem quality"
      label="Default gem quality"
      min={0}
      max={MAX_DEFAULT_GEM_QUALITY}
      value={draft}
      onChange={setDraft}
      onCommit={() => {
        const next = parsedQuality(draft);
        setDraft(String(next));
        if (next !== quality) {
          onCommit(next);
        }
      }}
    />
  );
}

/**
 * The Gem Options of the Skills tab (`SkillsTab.lua`): the gem list sort, the level and quality
 * of a new gem, and which gems the gem list shows. The build saves them.
 */
function GemOptionsSection({ game, options, onChange }: GemOptionsSectionProps): JSX.Element {
  function change(patch: Partial<GemOptions>): void {
    void onChange({ ...options, ...patch });
  }
  return (
    <section className="gem-options" aria-label="Gem Options">
      <h3>Gem Options</h3>
      <div className="form-row">
        <label className="check">
          <input
            type="checkbox"
            checked={options.sort_gems_by_dps}
            onChange={(event) => {
              change({ sort_gems_by_dps: event.target.checked });
            }}
          />
          Sort gems by DPS
        </label>
        <ChoiceSelect
          label="Sort stat"
          choices={SORT_FIELD_CHOICES}
          value={options.sort_gems_by_dps_field}
          onChange={(value) => {
            change({ sort_gems_by_dps_field: value });
          }}
        />
      </div>
      <div className="form-row">
        <ChoiceSelect
          label="Default gem level"
          choices={DEFAULT_LEVEL_CHOICES[game]}
          value={options.default_gem_level}
          onChange={(value) => {
            change({ default_gem_level: value });
          }}
        />
        <QualityField
          key={options.default_gem_quality}
          quality={options.default_gem_quality}
          onCommit={(quality) => {
            change({ default_gem_quality: quality });
          }}
        />
      </div>
      <div className="form-row">
        <ChoiceSelect
          label="Show support gems"
          choices={SUPPORT_TYPE_CHOICES[game]}
          value={options.show_support_gem_types}
          onChange={(value) => {
            change({ show_support_gem_types: value });
          }}
        />
        <label className="check">
          <input
            type="checkbox"
            checked={options.show_legacy_gems}
            onChange={(event) => {
              change({ show_legacy_gems: event.target.checked });
            }}
          />
          Show legacy gems
        </label>
      </div>
    </section>
  );
}

export { GemOptionsSection };
