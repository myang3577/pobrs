// A gem row of the Skills tab for tests.

import type { Game, GemView, UpdateGemInput } from "../../backend/types";
import { GemRow } from "../../tabs/skills/gem-row/GemRow";
import type { JSX } from "react";
import { stubGemSlotSource } from "./gem-ranker";
import { vi } from "vitest";

const FIRST_GROUP = 0;

interface GemRowOptions {
  readonly game: Game;
  readonly groupIndex?: number | undefined;
  readonly onUpdateGem?: ((input: UpdateGemInput) => Promise<boolean>) | undefined;
}

/** The gem at index 0 of a group in its table, with other edits that succeed and do nothing. */
function gemRowTable(gem: GemView, options: GemRowOptions): JSX.Element {
  const action = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
  return (
    <table>
      <tbody>
        <GemRow
          game={options.game}
          source={stubGemSlotSource(options.game)}
          gem={gem}
          groupTitle="Main"
          groupIndex={options.groupIndex ?? FIRST_GROUP}
          gemIndex={0}
          highlighted={false}
          matchesSocket={false}
          onHover={vi.fn<() => void>()}
          onHoverEnd={vi.fn<() => void>()}
          onToggleGem={action}
          onUpdateGem={options.onUpdateGem ?? action}
          onRemoveGem={action}
        />
      </tbody>
    </table>
  );
}

export { gemRowTable };
