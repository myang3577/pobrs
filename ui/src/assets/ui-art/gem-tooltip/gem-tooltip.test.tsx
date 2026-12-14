// Levels and call counts read clearer as literals.

// Fixtures mirror the JSON that the Rust commands return, including null.
/* oxlint-disable unicorn/no-null */

import type { GemTooltip, GemTooltipRequest } from "../../../backend/types/gems";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { openTab, renderLoadedPoe1 } from "../../../testing/test-support";
import { AssetManifestProvider } from "../AssetManifestProvider";
import type { Game } from "../../../backend/types";
import { GemHoverPreview } from "../GemHoverPreview";
import { GemTooltipProvider } from "./GemTooltipProvider";
import { createElement } from "react";

const ARC: GemTooltip = {
  color: "int",
  effects: [],
  gem_id: "Gems/Arc",
  is_support: false,
  level: 20,
  max_level: 20,
  name: "Arc",
  quality: 20,
  requirements: { dex: 0, int: 155, level: 70, str: 0 },
  skill_id: "ArcPlayer",
  state: null,
  tags: ["spell", "lightning"],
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
  it.each(["poe1", "poe2"] as const)("fetches and shows the %s gem tooltip", async (game) => {
    const fetch = vi.fn<Fetch>().mockResolvedValue(ARC);
    renderPreview(game, fetch);
    const tooltip = screen.getByRole("tooltip");
    await within(tooltip).findByText("Requires Level 70, 155 Int");
    expect(within(tooltip).getByText("Arc").className).toContain("gem-color-int");
    expect(within(tooltip).getByText("Spell, Lightning")).toBeDefined();
    expect(within(tooltip).getByText("Quality: +20%")).toBeDefined();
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

  it("shows the gem name and the error when the game data is not loaded", async () => {
    const fetch = vi.fn<Fetch>().mockRejectedValue(new Error("no game data loaded for PoE 2"));
    renderPreview("poe2", fetch);
    await screen.findByText("no game data loaded for PoE 2");
    expect(screen.getByText("Arc").className).toContain("gem-color-none");
  });

  it("reads a second hover of the same gem from the cache", async () => {
    const fetch = vi.fn<Fetch>().mockResolvedValue(ARC);
    const view = renderPreview("poe1", fetch);
    await screen.findByText("Level: 20 / 20");
    view.rerender(previewTree("poe1", fetch, false));
    expect(screen.queryByRole("tooltip")).toBeNull();
    view.rerender(previewTree("poe1", fetch));
    expect(screen.getByText("Level: 20 / 20")).toBeDefined();
    expect(fetch).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({ nameSpec: "Arc" }));
  });

  it("shows the mock tooltip of a hovered gem in the Skills tab", async () => {
    await renderLoadedPoe1();
    openTab("Skills");
    const name = await screen.findByRole("combobox", { name: "Gem name of Cleave" });
    expect(name.className).toContain("gem-color-str");
    fireEvent.mouseEnter(name);
    const tooltip = await screen.findByRole("tooltip");
    await within(tooltip).findByText("Attack Damage: 150% of base");
    expect(within(tooltip).getByText("Requires Level 70, 155 Str")).toBeDefined();
  });
});
