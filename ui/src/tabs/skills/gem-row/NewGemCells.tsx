import type { Game } from "../../../backend/types";
import type { JSX } from "react";

interface NewGemCellsProps {
  readonly game: Game;
  readonly groupTitle: string;
}

/**
 * The cells after `Gem name:` of the gem slot after the last gem (`SkillsTab:UpdateGemSlots`,
 * `#gemList + 1`). They are empty and disabled until the slot has a gem.
 */
function NewGemCells({ game, groupTitle }: NewGemCellsProps): JSX.Element {
  return (
    <>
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
    </>
  );
}

export { NewGemCells };
