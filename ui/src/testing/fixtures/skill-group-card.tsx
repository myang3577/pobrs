// The selected skill group of the Skills tab for tests.

import type { Game, GroupGemStates, SkillGroupView } from "../../backend/types";
import type { LoadGemStates } from "../../tabs/skills/gem-row/use-group-gem-states";
import { SkillGroupCard } from "../../tabs/skills/SkillGroupCard";
import { render } from "@testing-library/react";
import { stubRanker } from "../test-support";
import { vi } from "vitest";

const NO_GEMS = { error: undefined, items: [], status: "ready" } as const;
const NO_STATES: GroupGemStates = { active_skills: [], gems: [] };

interface CardOptions {
  readonly game?: Game | undefined;
  /** The gem states that the card loads for the group. */
  readonly states?: GroupGemStates | undefined;
}

/** Renders the detail pane of `group` with edits that succeed and do nothing. */
function renderSkillGroupCard(group: SkillGroupView, options: CardOptions = {}): void {
  const { game = "poe1", states = NO_STATES } = options;
  const action = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
  const loadGemStates = vi.fn<LoadGemStates>().mockResolvedValue(states);
  render(
    <SkillGroupCard
      group={group}
      groupIndex={0}
      game={game}
      gems={NO_GEMS}
      ranker={stubRanker(game)}
      slotImbuedElsewhere={false}
      loadGemStates={loadGemStates}
      onToggleGroup={action}
      onToggleGem={action}
      onSetFullDps={action}
      onSetImbuedSupport={action}
      onOptimiseSockets={action}
      onUpdateGroup={action}
      onAddGem={action}
      onReplaceGem={action}
      onRemoveGem={action}
      onUpdateGem={action}
    />,
  );
}

export { renderSkillGroupCard };
