// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { GemView, UpdateGemInput } from "../../../backend/types";
import { ConfigNumberInput } from "../../config/ConfigNumberInput";
import { GemCorruptionSelect } from "./GemCorruptionSelect";
import type { JSX } from "react";
import { VaalSkillToggles } from "./VaalSkillToggles";

const GEM_LEVEL_MIN = 1;
const GEM_LEVEL_MAX = 40;
const GEM_QUALITY_MIN = 0;
const GEM_QUALITY_MAX = 100;

/** The fields of a gem to change. */
type GemUpdate = Omit<UpdateGemInput, "gemIndex" | "groupIndex">;

interface GemOwnFieldsProps {
  readonly gem: GemView;
  readonly level: number;
  readonly quality: number;
  readonly onUpdate: (update: GemUpdate) => Promise<boolean>;
}

/** Level, quality, corruption, and Vaal skills of a gem. The source of a granted gem sets them. */
function GemOwnFields({ gem, level, quality, onUpdate }: GemOwnFieldsProps): JSX.Element {
  if (gem.is_granted) {
    return (
      <span className="muted">
        {level}/{quality}
      </span>
    );
  }
  return (
    <>
      <ConfigNumberInput
        key={`level:${level}`}
        name={`Level of ${gem.name_spec}`}
        className="gem-number"
        value={String(level)}
        min={GEM_LEVEL_MIN}
        max={GEM_LEVEL_MAX}
        integer
        onCommit={async (next) => onUpdate({ level: next })}
      />
      <ConfigNumberInput
        key={`quality:${quality}`}
        name={`Quality of ${gem.name_spec}`}
        className="gem-number"
        value={String(quality)}
        min={GEM_QUALITY_MIN}
        max={GEM_QUALITY_MAX}
        integer
        onCommit={async (next) => onUpdate({ quality: next })}
      />
      {gem.corruption !== null && !gem.is_support && (
        <GemCorruptionSelect
          gemName={gem.name_spec}
          corruption={gem.corruption}
          onChange={(corruption) => {
            void onUpdate({ corruption });
          }}
        />
      )}
      <VaalSkillToggles skills={gem.vaal_skills} onUpdate={onUpdate} />
    </>
  );
}

export { GemOwnFields };
