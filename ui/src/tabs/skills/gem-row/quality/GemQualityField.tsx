import type { Game, GemView } from "../../../../backend/types";
import { GemLevelQualityField } from "../GemLevelQualityField";
import { GemQualityTooltip } from "./GemQualityTooltip";
import type { JSX } from "react";
import { gemColorClass } from "../../../../assets/ui-art/gem-tooltip/gem-color";
import { useHover } from "../../preview/use-hover";

const GEM_QUALITY_MIN = 0;
const GEM_QUALITY_MAX = 100;

interface GemQualityFieldProps {
  readonly game: Game;
  readonly gem: GemView;
  /** Whether the gem is in a socket of its color (`PoE` 1). */
  readonly matchesSocket: boolean;
  readonly level: number;
  readonly quality: number;
  readonly groupIndex: number;
  readonly gemIndex: number;
  readonly onCommit: (quality: number) => Promise<boolean>;
}

/** The frame of the quality of a `PoE` 1 gem in a socket of its color (`quality.borderFunc`). */
function frameClass(game: Game, gem: GemView, matchesSocket: boolean): string {
  if (game === "poe1" && matchesSocket) {
    return `skill-hover gem-socket-match ${gemColorClass(gem.color)}`;
  }
  return "skill-hover";
}

/** `Quality:` of a gem, with the quality stats and the stat changes of quality 20 on hover. */
function GemQualityField(props: GemQualityFieldProps): JSX.Element {
  const { game, gem, level, quality, groupIndex, gemIndex } = props;
  const hover = useHover();
  return (
    // The tooltip follows the hover and the focus of the field inside.
    <span
      className={frameClass(game, gem, props.matchesSocket)}
      onMouseEnter={hover.handleShow}
      onMouseLeave={hover.handleHide}
      onFocus={hover.handleShow}
      onBlur={hover.handleHide}
    >
      <GemLevelQualityField
        name={`Quality of ${gem.name_spec}`}
        value={quality}
        fixed={gem.is_granted}
        min={GEM_QUALITY_MIN}
        max={GEM_QUALITY_MAX}
        onCommit={props.onCommit}
      />
      {hover.open && (
        <GemQualityTooltip gem={gem} level={level} groupIndex={groupIndex} gemIndex={gemIndex} />
      )}
    </span>
  );
}

export { GemQualityField };
