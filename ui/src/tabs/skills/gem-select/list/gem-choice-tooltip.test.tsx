// Gem levels read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Each test renders once, so inline prop objects cost nothing.
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

import { describe, expect, it, vi } from "vitest";
import { GemChoiceTooltip } from "./GemChoiceTooltip";
import type { GemOption } from "../../../../backend/types";
import type { GemTooltip } from "../../../../backend/types/gems";
import type { GemTooltipFetch } from "../../../../assets/ui-art/gem-tooltip/gem-tooltip-loader";
import { GemTooltipProvider } from "../../../../assets/ui-art/gem-tooltip/GemTooltipProvider";
import type { LoadChosenGemLevel } from "../../preview/skill-edit-preview";
import { SkillEditPreviewContext } from "../../preview/skill-edit-preview";
import { render } from "@testing-library/react";

const SPELL_ECHO: GemOption = {
  can_imbue: true,
  color: "int",
  default_level: 20,
  gem_id: "Gems/Spell Echo",
  is_exceptional: false,
  is_support: true,
  level_requirement: 1,
  listing: "listed",
  name: "Spell Echo",
  skill_id: "SpellEcho",
  tags: ["support", "spell"],
};

async function noTooltip(): Promise<GemTooltip> {
  await Promise.resolve();
  throw new Error("no tooltip");
}

describe("gem choice tooltip", () => {
  it("shows the gem at the level that the Gem Options give a chosen gem", async () => {
    const loadGemLevel = vi.fn<LoadChosenGemLevel>().mockResolvedValue(1);
    const getGemTooltip = vi.fn<GemTooltipFetch>(noTooltip);
    render(
      <GemTooltipProvider getGemTooltip={getGemTooltip}>
        <SkillEditPreviewContext value={{ load: undefined, loadGemLevel, revision: 1 }}>
          <GemChoiceTooltip gem={SPELL_ECHO} groupIndex={0} gemIndex={1} quality={0} />
        </SkillEditPreviewContext>
      </GemTooltipProvider>,
    );
    await vi.waitFor(() => {
      expect(getGemTooltip).toHaveBeenCalledWith(
        expect.objectContaining({ gemId: "Gems/Spell Echo", level: 1, quality: 0 }),
      );
    });
    expect(loadGemLevel).toHaveBeenCalledExactlyOnceWith("Gems/Spell Echo");
    expect(getGemTooltip).not.toHaveBeenCalledWith(expect.objectContaining({ level: 20 }));
  });
});
