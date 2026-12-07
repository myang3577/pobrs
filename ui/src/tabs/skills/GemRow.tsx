// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { Game, GemView, UpdateGemInput } from "../../backend/types";
import { ConfigNumberInput } from "../config/ConfigNumberInput";
import { GemCalcFields } from "./controls/GemCalcFields";
import { GemHoverPreview } from "../../assets/ui-art/GemHoverPreview";
import { GemIcon } from "../../assets/ui-art/GemIcon";
import type { JSX } from "react";
import { gemColorClass } from "../../assets/ui-art/gem-tooltip/gem-tooltip-format";
import { statusBadge } from "../../shared/status-badge";
import { useState } from "react";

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
  readonly game: Game;
  readonly gem: GemView;
  readonly groupIndex: number;
  readonly gemIndex: number;
  readonly onToggleGem: (groupIndex: number, gemIndex: number) => Promise<boolean>;
  readonly onUpdateGem: (input: UpdateGemInput) => Promise<boolean>;
  readonly onSetGemSkillPart: SetGemSkillPart;
  readonly onRemoveGem: (groupIndex: number, gemIndex: number) => Promise<boolean>;
}

/** One gem with enable toggle, level/quality/count/mine/stage/part controls, and Remove button. */
function GemRow({
  game,
  gem,
  groupIndex,
  gemIndex,
  onToggleGem,
  onUpdateGem,
  onSetGemSkillPart,
  onRemoveGem,
}: GemRowProps): JSX.Element {
  const [hovered, setHovered] = useState(false);
  const level = gem.level ?? GEM_LEVEL_MIN;
  const quality = gem.quality ?? GEM_QUALITY_MIN;
  const skillId = gem.skill_id ?? undefined;
  const base = { gemIndex, groupIndex };
  return (
    <li className={statusBadge(gem.enabled, "", "").className}>
      {/* Visual hover preview is mirrored by keyboard focus on the checkbox inside. */}
      {/* oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions */}
      <label
        className="check"
        onMouseEnter={() => {
          setHovered(true);
        }}
        onMouseLeave={() => {
          setHovered(false);
        }}
      >
        <input
          type="checkbox"
          checked={gem.enabled}
          aria-label={`Enable gem ${gem.name_spec}`}
          onChange={() => {
            void onToggleGem(groupIndex, gemIndex);
          }}
          onFocus={() => {
            setHovered(true);
          }}
          onBlur={() => {
            setHovered(false);
          }}
        />{" "}
        <GemIcon nameSpec={gem.name_spec} skillId={skillId} />
        <span className={gemColorClass(gem.color)}>{gem.name_spec}</span>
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
        <GemCalcFields
          game={game}
          gem={gem}
          groupIndex={groupIndex}
          gemIndex={gemIndex}
          onUpdateGem={onUpdateGem}
          onSetGemSkillPart={onSetGemSkillPart}
        />
      </span>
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
      {hovered && (
        <GemHoverPreview
          nameSpec={gem.name_spec}
          skillId={skillId}
          level={level}
          quality={quality}
        />
      )}
    </li>
  );
}

export { GemRow };
export type { SetGemSkillPart };
