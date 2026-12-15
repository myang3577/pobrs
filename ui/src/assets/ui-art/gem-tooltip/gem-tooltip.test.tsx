// Levels and call counts read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Fixtures mirror the JSON that the Rust commands return, including null.
/* oxlint-disable unicorn/no-null */

import type { GemTooltip, GemTooltipLine, GemTooltipRequest } from "../../../backend/types/gems";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { openTab, renderLoadedPoe1 } from "../../../testing/test-support";
import { AssetManifestProvider } from "../AssetManifestProvider";
import type { Game } from "../../../backend/types";
import { GemHoverPreview } from "../GemHoverPreview";
import { GemTooltipProvider } from "./GemTooltipProvider";
import { createElement } from "react";

const SEPARATOR: GemTooltipLine = { spans: [], style: "separator" };

const ARC: GemTooltip = {
  color: "int",
  gem_id: "Gems/Arc",
  lines: [
    { spans: [{ color: "gem", text: "Arc" }], style: "title" },
    SEPARATOR,
    { spans: [{ color: "label", text: "Spell, Lightning" }], style: "body" },
    {
      spans: [
        { color: "label", text: "Quality: +" },
        { color: "magic", text: "20%" },
      ],
      style: "body",
    },
    SEPARATOR,
    {
      spans: [
        { color: "unsupported", text: "Chains +1 Times" },
        { color: "label", text: " (Not supported in PoB yet)" },
      ],
      style: "body",
    },
    { spans: [{ color: "unique", text: "A flavour line." }], style: "italic" },
  ],
  name: "Arc",
  quality_lines: [],
  skill_id: "ArcPlayer",
};

type Fetch = (request: GemTooltipRequest) => Promise<GemTooltip>;

function previewTree(game: Game, fetch: Fetch, shown = true): ReturnType<typeof createElement> {
  const preview = createElement(GemHoverPreview, {
    level: 20,
    nameSpec: "Arc",
    quality: 20,
    skillId: "ArcPlayer",
  });
  const cached = createElement(GemTooltipProvider, { getGemTooltip: fetch }, shown && preview);
  return createElement(AssetManifestProvider, { game, manifest: undefined }, cached);
}

function renderPreview(game: Game, fetch: Fetch): ReturnType<typeof render> {
  return render(previewTree(game, fetch));
}

describe("gem hover tooltip", () => {
  it.each(["poe1", "poe2"] as const)("fetches and shows the %s gem tooltip lines", async (game) => {
    const fetch = vi.fn<Fetch>().mockResolvedValue(ARC);
    renderPreview(game, fetch);
    const tooltip = screen.getByRole("tooltip");
    await within(tooltip).findByText("Spell, Lightning");
    expect(tooltip.textContent).toContain("Quality: +20%");
    expect(fetch).toHaveBeenCalledExactlyOnceWith({
      game,
      gemId: null,
      level: 20,
      nameSpec: "Arc",
      quality: 20,
      skillId: "ArcPlayer",
      socket: null,
    });
  });

  it("shows the gem name in its attribute color and a rule for each separator", async () => {
    renderPreview("poe1", vi.fn<Fetch>().mockResolvedValue(ARC));
    const tooltip = screen.getByRole("tooltip");
    await within(tooltip).findByText("Spell, Lightning");
    expect(within(tooltip).getByText("Arc").closest("p")?.className).toContain("gem-color-int");
    expect(tooltip.querySelectorAll("hr.gem-tooltip-separator")).toHaveLength(2);
  });

  it("colors each span and adds the note to an unsupported stat", async () => {
    renderPreview("poe1", vi.fn<Fetch>().mockResolvedValue(ARC));
    const tooltip = screen.getByRole("tooltip");
    await within(tooltip).findByText("Spell, Lightning");
    expect(within(tooltip).getByText("20%").dataset["color"]).toBe("magic");
    expect(within(tooltip).getByText("Chains +1 Times").dataset["color"]).toBe("unsupported");
    expect(tooltip.textContent).toContain("Chains +1 Times (Not supported in PoB yet)");
    const flavour = within(tooltip).getByText("A flavour line.").closest("p");
    expect(flavour?.className).toBe("gem-tooltip-italic");
  });

  it("shows the gem name and the error when the game data is not loaded", async () => {
    const fetch = vi.fn<Fetch>().mockRejectedValue(new Error("no game data loaded for PoE 2"));
    renderPreview("poe2", fetch);
    await screen.findByText("no game data loaded for PoE 2");
    expect(screen.getByText("Arc").className).toContain("gem-color-none");
  });

  it("reads a second hover of the same gem from the cache", async () => {
    const fetch = vi.fn<Fetch>().mockResolvedValue(ARC);
    const view = renderPreview("poe1", fetch);
    await screen.findByText("Spell, Lightning");
    view.rerender(previewTree("poe1", fetch, false));
    expect(screen.queryByRole("tooltip")).toBeNull();
    view.rerender(previewTree("poe1", fetch));
    expect(screen.getByText("Spell, Lightning")).toBeDefined();
    expect(fetch).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({ nameSpec: "Arc" }));
  });

  it("shows the mock tooltip of a hovered gem in the Skills tab", async () => {
    await renderLoadedPoe1();
    openTab("Skills");
    const name = await screen.findByRole("combobox", { name: "Gem name of Cleave" });
    expect(name.className).toContain("gem-color-str");
    fireEvent.mouseEnter(name);
    const tooltip = await screen.findByRole("tooltip");
    await within(tooltip).findByText("150% of base");
    expect(tooltip.textContent).toContain("Attack Damage: 150% of base");
    expect(tooltip.textContent).toContain("Requires Level 70, 155 Str");
  });
});
