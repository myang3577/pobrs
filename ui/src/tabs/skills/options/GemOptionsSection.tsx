// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Zero is the lowest quality, which reads clearer as a literal.
/* oxlint-disable eslint/no-magic-numbers */

// The choice list and quality field are small local components.
/* oxlint-disable react/no-multi-comp */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import {
  DEFAULT_LEVEL_CHOICES,
  MAX_DEFAULT_GEM_QUALITY,
  SORT_FIELD_CHOICES,
  SUPPORT_TYPE_CHOICES,
} from "./gem-option-choices";
import { useId, useState } from "react";
import type { Choice } from "./gem-option-choices";
import type { Game } from "../../../backend/types";
import type { GemOptions } from "../../../backend/types/gems";
import type { JSX } from "react";

interface GemOptionsSectionProps {
  readonly game: Game;
  readonly options: GemOptions;
  readonly onChange: (options: GemOptions) => Promise<boolean>;
}

interface ChoiceSelectProps<TValue extends string> {
  readonly id?: string | undefined;
  readonly ariaLabel?: string | undefined;
  readonly choices: readonly Choice<TValue>[];
  readonly value: TValue;
  readonly onChange: (value: TValue) => void;
}

/** A choice select whose title reflects the chosen option's description. */
function ChoiceSelect<TValue extends string>({
  id,
  ariaLabel,
  choices,
  value,
  onChange,
}: ChoiceSelectProps<TValue>): JSX.Element {
  return (
    <select
      id={id}
      aria-label={ariaLabel}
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

/** The default quality input. It saves the clamped whole number on blur or Enter. */
function QualityInput({
  id,
  quality,
  onCommit,
}: {
  readonly id: string;
  readonly quality: number;
  readonly onCommit: (quality: number) => void;
}): JSX.Element {
  const [draft, setDraft] = useState(String(quality));
  function commit(): void {
    const next = parsedQuality(draft);
    setDraft(String(next));
    if (next !== quality) {
      onCommit(next);
    }
  }
  return (
    <input
      id={id}
      type="number"
      min={0}
      max={MAX_DEFAULT_GEM_QUALITY}
      value={draft}
      onChange={(event) => {
        setDraft(event.target.value);
      }}
      onBlur={commit}
      onKeyDown={(event) => {
        if (event.key === "Enter") {
          commit();
        }
      }}
    />
  );
}

/**
 * The Gem Options of the Skills tab (`SkillsTab.lua:127-154`): 5 vertical rows stacked inside the
 * left column with labels aligned left of each input/checkbox.
 */
function GemOptionsSection({ game, options, onChange }: GemOptionsSectionProps): JSX.Element {
  const sortId = useId();
  const levelId = useId();
  const qualityId = useId();
  const supportId = useId();
  const legacyId = useId();

  function change(patch: Partial<GemOptions>): void {
    void onChange({ ...options, ...patch });
  }

  return (
    <section className="gem-options" aria-label="Gem Options">
      <h3>Gem Options</h3>
      <div className="gem-options-grid">
        <label htmlFor={sortId} className="gem-options-label">
          Sort gems by DPS:
        </label>
        <div className="gem-options-control">
          <input
            id={sortId}
            type="checkbox"
            checked={options.sort_gems_by_dps}
            onChange={(event) => {
              change({ sort_gems_by_dps: event.target.checked });
            }}
          />
          <ChoiceSelect
            ariaLabel="Sort stat"
            choices={SORT_FIELD_CHOICES}
            value={options.sort_gems_by_dps_field}
            onChange={(value) => {
              change({ sort_gems_by_dps_field: value });
            }}
          />
        </div>

        <label htmlFor={levelId} className="gem-options-label">
          Default gem level:
        </label>
        <div className="gem-options-control">
          <ChoiceSelect
            id={levelId}
            choices={DEFAULT_LEVEL_CHOICES[game]}
            value={options.default_gem_level}
            onChange={(value) => {
              change({ default_gem_level: value });
            }}
          />
        </div>

        <label htmlFor={qualityId} className="gem-options-label">
          Default gem quality:
        </label>
        <div className="gem-options-control">
          <QualityInput
            key={options.default_gem_quality}
            id={qualityId}
            quality={options.default_gem_quality}
            onCommit={(quality) => {
              change({ default_gem_quality: quality });
            }}
          />
        </div>

        <label htmlFor={supportId} className="gem-options-label">
          Show support gems:
        </label>
        <div className="gem-options-control">
          <ChoiceSelect
            id={supportId}
            choices={SUPPORT_TYPE_CHOICES[game]}
            value={options.show_support_gem_types}
            onChange={(value) => {
              change({ show_support_gem_types: value });
            }}
          />
        </div>

        <label htmlFor={legacyId} className="gem-options-label">
          Show legacy gems:
        </label>
        <div className="gem-options-control">
          <input
            id={legacyId}
            type="checkbox"
            checked={options.show_legacy_gems}
            onChange={(event) => {
              change({ show_legacy_gems: event.target.checked });
            }}
          />
        </div>
      </div>
    </section>
  );
}

export { GemOptionsSection };
