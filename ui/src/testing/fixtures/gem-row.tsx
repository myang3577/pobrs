// A gem row of the Skills tab and the level of chosen gems for tests.

import type { Game, GemView, UpdateGemInput } from "../../backend/types";
import type { JSX, ReactNode } from "react";
import { GemRow } from "../../tabs/skills/gem-row/GemRow";
import { SkillEditPreviewContext } from "../../tabs/skills/preview/skill-edit-preview";
import { stubGemSlotSource } from "./gem-ranker";
import { vi } from "vitest";

const FIRST_GROUP = 0;
/** The level of every chosen gem: the natural maximum level of most gems. */
const CHOSEN_GEM_LEVEL = 20;
const BUILD_REVISION = 1;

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

async function chosenGemLevel(): Promise<number> {
  await Promise.resolve();
  return CHOSEN_GEM_LEVEL;
}

const CHOSEN_GEM_PREVIEW = {
  load: undefined,
  loadGemLevel: chosenGemLevel,
  revision: BUILD_REVISION,
};

/** `children` with the level of chosen gems, which the gem tooltips of the gem list show. */
function withChosenGemLevel(children: ReactNode): JSX.Element {
  return <SkillEditPreviewContext value={CHOSEN_GEM_PREVIEW}>{children}</SkillEditPreviewContext>;
}

export { gemRowTable, withChosenGemLevel };
