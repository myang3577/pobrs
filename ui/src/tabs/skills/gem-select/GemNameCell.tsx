// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { GemOption, GemView } from "../../../backend/types";
import type { GameList } from "../../use-game-list";
import type { GemRanker } from "../ranking/format-rank";
import { GemSelect } from "./GemSelect";
import type { JSX } from "react";

/** The choice of a gem in a gem slot: the slot after the last gem adds it, others replace. */
type ChooseGem = (gemIndex: number, gem: GemOption) => Promise<boolean>;

/** The gem list, the ranking, and the edits of the gem comboboxes of a group. */
interface GemSlotSource {
  readonly gems: GameList<GemOption>;
  readonly ranker: GemRanker;
  readonly onChooseGem: ChooseGem;
}

function cellClass(highlighted: boolean): string {
  if (highlighted) {
    return "gem-name-cell gem-supporting";
  }
  return "gem-name-cell";
}

interface GemNameCellProps {
  readonly source: GemSlotSource;
  /** The gem of the slot. `undefined` for the slot after the last gem. */
  readonly gem: GemView | undefined;
  readonly label: string;
  readonly groupIndex: number;
  readonly gemIndex: number;
  /** Whether the hovered gem supports this gem or this gem supports it. */
  readonly highlighted: boolean;
  /** Starts the support highlight of the other gems. */
  readonly onHover: (gemIndex: number) => void;
  /** Ends the support highlight. */
  readonly onHoverEnd: () => void;
  readonly onRemove: () => void;
  readonly onNote: (() => void) | undefined;
}

/** The `Gem name:` cell of a gem slot: the gem combobox of the slot. */
function GemNameCell(props: GemNameCellProps): JSX.Element {
  const { gem, gemIndex, source } = props;
  return (
    <td className={cellClass(props.highlighted)}>
      <GemSelect
        label={props.label}
        groupIndex={props.groupIndex}
        gemIndex={gemIndex}
        gem={gem}
        gems={source.gems}
        ranker={source.ranker}
        disabled={gem?.is_granted === true}
        newGroupFocus={gem === undefined}
        onChoose={async (option) => source.onChooseGem(gemIndex, option)}
        onRemove={props.onRemove}
        onHover={() => {
          props.onHover(gemIndex);
        }}
        onHoverEnd={props.onHoverEnd}
        onNote={props.onNote}
      />
    </td>
  );
}

export { GemNameCell };
export type { GemSlotSource };
