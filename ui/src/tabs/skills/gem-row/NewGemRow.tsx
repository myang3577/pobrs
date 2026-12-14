import type { Game } from "../../../backend/types";
import { GemNameCell } from "../gem-select/GemNameCell";
import type { GemSlotSource } from "../gem-select/GemNameCell";
import type { JSX } from "react";

interface NewGemRowProps {
  readonly game: Game;
  readonly source: GemSlotSource;
  readonly groupIndex: number;
  /** The slot after the last gem: the gem count of the group. */
  readonly gemIndex: number;
  readonly groupTitle: string;
}

function noAction(): void {
  // The slot has no gem to highlight or remove.
}

/**
 * The gem slot after the last gem, whose gem combobox adds a gem (`SkillsTab:UpdateGemSlots`,
 * `#gemList + 1`). Its other controls are empty and disabled until it has a gem.
 */
function NewGemRow({
  game,
  source,
  groupIndex,
  gemIndex,
  groupTitle,
}: NewGemRowProps): JSX.Element {
  return (
    <tr>
      <td>
        <button
          type="button"
          className="gem-delete"
          aria-label={`Remove the new gem of ${groupTitle}`}
          title="Remove this gem."
          disabled
        >
          x
        </button>
      </td>
      <GemNameCell
        source={source}
        gem={undefined}
        label={`Gem name for ${groupTitle}`}
        groupIndex={groupIndex}
        gemIndex={gemIndex}
        highlighted={false}
        onHover={noAction}
        onHoverEnd={noAction}
        onRemove={noAction}
        onNote={undefined}
      />
      <td>
        <input
          type="text"
          className="gem-number"
          aria-label={`Level of the new gem of ${groupTitle}`}
          value=""
          disabled
          readOnly
        />
      </td>
      <td>
        <input
          type="text"
          className="gem-number"
          aria-label={`Quality of the new gem of ${groupTitle}`}
          value=""
          disabled
          readOnly
        />
      </td>
      <td className="gem-enabled-cell">
        <input
          type="checkbox"
          aria-label={`Enable the new gem of ${groupTitle}`}
          checked={false}
          disabled
          readOnly
        />
      </td>
      <td aria-label="Count" />
      {game === "poe2" && <td aria-label="Corrupt" />}
      <td aria-label="Error" className="gem-error" />
    </tr>
  );
}

export { NewGemRow };
