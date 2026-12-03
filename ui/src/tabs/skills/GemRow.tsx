// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Gem count one is the default and needs no label.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { GemView, UpdateGemInput } from "../../backend/types";
import { ConfigNumberInput } from "../config/ConfigNumberInput";
import type { JSX } from "react";
import { statusBadge } from "../../status-badge";

const GEM_LEVEL_MIN = 1;
const GEM_LEVEL_MAX = 40;
const GEM_QUALITY_MIN = 0;
const GEM_QUALITY_MAX = 100;

/** Selects the 1-based skill part of a gem. Resolves to whether the edit worked. */
type SetGemSkillPart = (
  groupIndex: number,
  gemIndex: number,
  skillPart: number,
) => Promise<boolean>;

interface GemRowProps {
  readonly gem: GemView;
  readonly groupIndex: number;
  readonly gemIndex: number;
  readonly onToggleGem: (groupIndex: number, gemIndex: number) => Promise<boolean>;
  readonly onUpdateGem: (input: UpdateGemInput) => Promise<boolean>;
  readonly onSetGemSkillPart: SetGemSkillPart;
  readonly onRemoveGem: (groupIndex: number, gemIndex: number) => Promise<boolean>;
}

/** One gem with an enable toggle, level/quality fields, and a Remove button. */
function GemRow({
  gem,
  groupIndex,
  gemIndex,
  onToggleGem,
  onUpdateGem,
  onSetGemSkillPart,
  onRemoveGem,
}: GemRowProps): JSX.Element {
  const level = gem.level ?? GEM_LEVEL_MIN;
  const quality = gem.quality ?? GEM_QUALITY_MIN;
  const base = { gemIndex, groupIndex };
  // An imported part can be out of range. The calculation clamps it, so the select does too.
  const part = Math.min(Math.max(gem.skill_part ?? 1, 1), gem.part_count);
  const parts = Array.from({ length: gem.part_count }, (_unused, index) => index + 1);
  return (
    <li className={statusBadge(gem.enabled, "", "").className}>
      <label className="check">
        <input
          type="checkbox"
          checked={gem.enabled}
          aria-label={`Enable gem ${gem.name_spec}`}
          onChange={() => {
            void onToggleGem(groupIndex, gemIndex);
          }}
        />{" "}
        <span>{gem.name_spec}</span>
      </label>{" "}
      <span className="gem-fields">
        <ConfigNumberInput
          key={`level:${level}`}
          name={`Level of ${gem.name_spec}`}
          className="gem-number"
          value={String(level)}
          min={GEM_LEVEL_MIN}
          max={GEM_LEVEL_MAX}
          integer
          onCommit={async (next) => onUpdateGem({ ...base, level: next })}
        />
        <ConfigNumberInput
          key={`quality:${quality}`}
          name={`Quality of ${gem.name_spec}`}
          className="gem-number"
          value={String(quality)}
          min={GEM_QUALITY_MIN}
          max={GEM_QUALITY_MAX}
          integer
          onCommit={async (next) => onUpdateGem({ ...base, quality: next })}
        />
        {gem.part_count > 1 && (
          <label className="gem-part">
            Part{" "}
            <select
              aria-label={`Part of ${gem.name_spec}`}
              value={part}
              onChange={(event) => {
                void onSetGemSkillPart(groupIndex, gemIndex, Number(event.target.value));
              }}
            >
              {parts.map((option) => (
                <option key={option} value={option}>
                  {option}
                </option>
              ))}
            </select>
          </label>
        )}
      </span>
      {gem.count > 1 && <span className="muted"> ×{gem.count}</span>}
      {!gem.enabled && <span className="muted"> (disabled)</span>}{" "}
      <button
        type="button"
        className="gem-remove"
        aria-label={`Remove gem ${gem.name_spec}`}
        onClick={() => {
          void onRemoveGem(groupIndex, gemIndex);
        }}
      >
        Remove
      </button>
    </li>
  );
}

export { GemRow };
export type { SetGemSkillPart };
