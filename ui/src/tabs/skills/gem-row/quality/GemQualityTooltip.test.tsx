// A test renders its providers inline, as the app does.
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

import type { GemTooltip, GemTooltipRequest } from "../../../../backend/types/gems";
import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { GemQualityTooltip } from "./GemQualityTooltip";
import { GemTooltipProvider } from "../../../../assets/ui-art/gem-tooltip/GemTooltipProvider";
import type { PreviewSkillEdit } from "../../preview/skill-edit-preview";
import { SkillEditPreviewContext } from "../../preview/skill-edit-preview";
import type { StatDelta } from "../../../../backend/types";
import { plainGem } from "../../../../testing/fixtures/gems";

const SPARK: GemTooltip = {
  color: "int",
  gem_id: "Gems/Spark",
  lines: [],
  name: "Spark",
  quality_lines: [
    { spans: [{ color: "gem", text: "Spark" }], style: "title" },
    { spans: [{ color: "normal", text: "At +20% Quality:" }], style: "body" },
    { spans: [{ color: "magic", text: "+2 Projectiles" }], style: "body" },
  ],
  skill_id: "Spark",
};

const GAIN: StatDelta = {
  after: 1100,
  before: 1000,
  delta: 100,
  improved: true,
  line: "+100 Hit DPS",
  stat: "TotalDPS",
};

function renderTooltip(): void {
  const fetch = vi.fn<(request: GemTooltipRequest) => Promise<GemTooltip>>();
  fetch.mockResolvedValue(SPARK);
  const load = vi.fn<PreviewSkillEdit>().mockResolvedValue([GAIN]);
  render(
    <GemTooltipProvider getGemTooltip={fetch}>
      <SkillEditPreviewContext value={{ load, loadGemLevel: undefined, revision: 1 }}>
        <GemQualityTooltip gem={plainGem("Spark")} level={20} groupIndex={0} gemIndex={1} />
      </SkillEditPreviewContext>
    </GemTooltipProvider>,
  );
}

describe("gem quality tooltip", () => {
  it("describes the quality stats of each skill at +20% quality in upstream colors", async () => {
    renderTooltip();
    const line = await screen.findByText("+2 Projectiles");
    expect(line.dataset["color"]).toBe("magic");
  });

  it("shows the quality stats above the stat changes of quality 20", async () => {
    renderTooltip();
    await screen.findByText("+100 Hit DPS");
    await screen.findByText("+2 Projectiles");
    const text = screen.getByRole("tooltip").textContent;
    expect(text).toMatch(/^SparkAt \+20% Quality:\+2 Projectiles.*Setting to 20 quality/u);
  });
});
