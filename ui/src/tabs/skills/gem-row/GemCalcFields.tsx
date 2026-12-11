// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Null mirrors Rust Option<u32>; numeric bounds read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, GemView, UpdateGemInput } from "../../../backend/types";
import { ConfigNumberInput } from "../../config/ConfigNumberInput";
import type { JSX } from "react";

const GEM_COUNT_MIN = 0;
const GEM_COUNT_MAX = 999;

interface GemCalcFieldsProps {
  readonly game: Game;
  readonly gem: GemView;
  readonly groupIndex: number;
  readonly gemIndex: number;
  readonly onUpdateGem: (input: UpdateGemInput) => Promise<boolean>;
  readonly onSetGemSkillPart: (
    groupIndex: number,
    gemIndex: number,
    skillPart: number,
  ) => Promise<boolean>;
}

function optionalValue(value: number | null): string {
  if (value === null) {
    return "";
  }
  return String(value);
}

/** Count, active mine count, active stage count, and skill part fields for one gem row. */
function GemCalcFields({
  game,
  gem,
  groupIndex,
  gemIndex,
  onUpdateGem,
  onSetGemSkillPart,
}: GemCalcFieldsProps): JSX.Element {
  const base = { gemIndex, groupIndex };
  // An imported part can be out of range. The calculation clamps it, so the select does too.
  const part = Math.min(Math.max(gem.skill_part ?? 1, 1), gem.part_count);
  const parts = Array.from({ length: gem.part_count }, (_unused, index) => index + 1);
  const mineText = optionalValue(gem.skill_mine_count);
  const stageText = optionalValue(gem.skill_stage_count);
  const showMines = !gem.is_support && game === "poe1";
  const showStages = !gem.is_support;

  return (
    <>
      {!gem.is_granted && (
        <label className="gem-field">
          Count{" "}
          <ConfigNumberInput
            key={`count:${gem.count}`}
            name={`Count of ${gem.name_spec}`}
            className="gem-number"
            value={String(gem.count)}
            min={GEM_COUNT_MIN}
            max={GEM_COUNT_MAX}
            integer
            onCommit={async (next) => onUpdateGem({ ...base, count: next })}
          />
        </label>
      )}
      {showMines && (
        <label className="gem-field">
          Mines{" "}
          <ConfigNumberInput
            key={`mines:${mineText}`}
            name={`Mines of ${gem.name_spec}`}
            className="gem-number"
            value={mineText}
            min={GEM_COUNT_MIN}
            max={GEM_COUNT_MAX}
            integer
            placeholder="—"
            onCommit={async (next) => onUpdateGem({ ...base, skillMineCount: next })}
            onClear={async () => onUpdateGem({ ...base, skillMineCount: null })}
          />
        </label>
      )}
      {showStages && (
        <label className="gem-field">
          Stages{" "}
          <ConfigNumberInput
            key={`stages:${stageText}`}
            name={`Stages of ${gem.name_spec}`}
            className="gem-number"
            value={stageText}
            min={GEM_COUNT_MIN}
            max={GEM_COUNT_MAX}
            integer
            placeholder="—"
            onCommit={async (next) => onUpdateGem({ ...base, skillStageCount: next })}
            onClear={async () => onUpdateGem({ ...base, skillStageCount: null })}
          />
        </label>
      )}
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
    </>
  );
}

export { GemCalcFields };
