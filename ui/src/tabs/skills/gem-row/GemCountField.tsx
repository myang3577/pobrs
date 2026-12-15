import type { Game, GemView } from "../../../backend/types";
import { countTooltip, showsCount } from "./gem-count";
import { ConfigNumberInput } from "../../config/ConfigNumberInput";
import type { JSX } from "react";

const GEM_COUNT_MIN = 0;
const GEM_COUNT_MAX = 999;

interface GemCountFieldProps {
  readonly game: Game;
  readonly gem: GemView;
  readonly onCommit: (count: number) => Promise<boolean>;
}

/** `Count:` of a skill gem, with the upstream note on hover. Supports have none. */
function GemCountField({ game, gem, onCommit }: GemCountFieldProps): JSX.Element | undefined {
  if (!showsCount(gem)) {
    return undefined;
  }
  return (
    <span title={countTooltip(game)}>
      <ConfigNumberInput
        key={`count:${gem.count}`}
        name={`Count of ${gem.name_spec}`}
        className="gem-number"
        value={String(gem.count)}
        min={GEM_COUNT_MIN}
        max={GEM_COUNT_MAX}
        integer
        onCommit={onCommit}
      />
    </span>
  );
}

export { GemCountField };
