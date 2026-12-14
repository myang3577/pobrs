// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { GemOption, IpcClient } from "../../backend/types";
import { POE1_XML, currentBuild, importBuild, loadData, openTab, renderApp } from "../test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import { mockGems } from "../../backend/mock-build/gems";

function gemList(): HTMLElement {
  return screen.getByRole("list", { name: "Gems for Main" });
}

function gemNames(): string[] {
  return within(gemList())
    .queryAllByRole("button")
    .map((button) => button.textContent ?? "");
}

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

/** Opens the gem browser with Sort gems by DPS off, so it lists all gems by name. */
async function browseGems(client: IpcClient): Promise<IpcClient> {
  await loadData("PoE 1");
  await importBuild(POE1_XML);
  openTab("Skills");
  const sort = screen.getByRole<HTMLInputElement>("checkbox", { name: "Sort gems by DPS:" });
  fireEvent.click(sort);
  await vi.waitFor(() => {
    expect(sort.checked).toBe(false);
  });
  fireEvent.click(screen.getByRole("button", { name: "Browse gems for Main" }));
  await within(await screen.findByRole("list", { name: "Gems for Main" })).findAllByRole("button");
  return client;
}

async function openBrowser(): Promise<IpcClient> {
  return renderApp().then(browseGems);
}

function choose(label: string, value: string): void {
  fireEvent.change(screen.getByLabelText(label), { target: { value } });
}

/** An active or support gem named like PoE 2 `Unleash`. Both kinds share the name. */
function unleash(isSupport: boolean): GemOption {
  let prefix = "";
  if (isSupport) {
    prefix = "Support";
  }
  return {
    can_imbue: false,
    color: "int",
    default_level: 20,
    gem_id: `Gem${prefix}Unleash`,
    is_exceptional: false,
    is_support: isSupport,
    level_requirement: 1,
    listing: "listed",
    name: "Unleash",
    skill_id: `${prefix}UnleashPlayer`,
    tags: [],
  };
}

describe("gem browser", () => {
  it("opens with all gems of the game, with kind and color", async () => {
    await openBrowser();
    expect(gemNames()).toHaveLength(mockGems("poe1").length);
    const fireball = within(gemList()).getByRole("button", { name: /^Fireball/u });
    expect(fireball.textContent).toContain("Active");
    expect(fireball.textContent).toContain("Int");
    const support = within(gemList()).getByRole("button", { name: /^Added Fire Damage/u });
    expect(support.textContent).toContain("Support");
  });

  it("shows a hint when the game data is not loaded", async () => {
    await renderApp();
    await importBuild(POE1_XML);
    openTab("Skills");
    fireEvent.click(screen.getByRole("button", { name: "Browse gems for Main" }));
    const hint = await screen.findByText("Load game data to list gems.");
    expect(hint.tagName).toBe("P");
  });

  it("searches by name", async () => {
    await openBrowser();
    fireEvent.change(screen.getByLabelText("Search gems for Main"), { target: { value: "arc" } });
    expect(gemNames()).toHaveLength(1);
  });

  it("searches by tag", async () => {
    await openBrowser();
    fireEvent.change(screen.getByLabelText("Search gems for Main"), {
      target: { value: "projectile" },
    });
    expect(gemNames().map((text) => text.slice(0, 6))).toStrictEqual(["Fireba", "Spectr"]);
  });

  it("shows a hint when a search has no match", async () => {
    await openBrowser();
    fireEvent.change(screen.getByLabelText("Search gems for Main"), { target: { value: "zzz" } });
    expect(screen.getByText("No matching gems.").tagName).toBe("P");
  });

  it("filters by kind", async () => {
    await openBrowser();
    choose("Gem kind for Main", "support");
    expect(gemNames()).toHaveLength(mockGems("poe1").filter((gem) => gem.is_support).length);
    expect(gemNames().every((text) => text.includes("Support"))).toBe(true);
  });

  it("filters by color and kind together", async () => {
    await openBrowser();
    choose("Gem kind for Main", "support");
    choose("Gem color for Main", "dex");
    expect(gemNames()).toHaveLength(1);
    expect(gemNames()[0]).toContain("Faster Attacks");

    choose("Gem kind for Main", "active");
    expect(gemNames()[0]).toContain("Spectral Throw");
  });

  it("lists all colors again after a reset", async () => {
    await openBrowser();
    choose("Gem color for Main", "str");
    expect(gemNames()).toHaveLength(2);
    choose("Gem color for Main", "all");
    expect(gemNames()).toHaveLength(mockGems("poe1").length);
  });

  it("fills the add gem form from a gem", async () => {
    await openBrowser();
    fireEvent.click(within(gemList()).getByRole("button", { name: /^Added Fire Damage/u }));
    expect(screen.getByLabelText<HTMLInputElement>("Gem name for Main").value).toBe(
      "Added Fire Damage Support",
    );
    const level = screen.getByLabelText<HTMLInputElement>("Gem level for Main");
    expect([level.value, level.placeholder]).toStrictEqual(["", "default"]);
  });

  it("adds a picked gem to the skill group", async () => {
    const client = await openBrowser();
    fireEvent.click(within(gemList()).getByRole("button", { name: /^Arc/u }));
    fireEvent.click(screen.getByRole("button", { name: "+ Add Gem" }));

    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      const gem = build.skills[0]?.gems.find((entry) => entry.name_spec === "Arc");
      expect(gem?.level).toBe(20);
    });
  });

  it.each([
    ["Support", "GemSupportUnleash", "SupportUnleashPlayer"],
    ["Active", "GemUnleash", "UnleashPlayer"],
  ])(
    "adds the %s gem when an active and a support gem share a name",
    async (kind, gemId, skillId) => {
      const client = await renderApp();
      vi.spyOn(client, "listGems").mockResolvedValue([unleash(false), unleash(true)]);
      await browseGems(client);
      const addGem = vi.spyOn(client, "addGem");
      fireEvent.click(within(gemList()).getByRole("button", { name: new RegExp(kind, "u") }));
      fireEvent.click(screen.getByRole("button", { name: "+ Add Gem" }));
      await vi.waitFor(() => {
        expect(addGem).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({ gemId, skillId }));
      });
    },
  );

  it("finds a legacy gem only after the user asks for legacy gems", async () => {
    const client = await renderApp();
    const legacy = {
      ...unleash(true),
      listing: "legacy" as const,
      name: "Awakened Cold Penetration",
    };
    vi.spyOn(client, "listGems").mockResolvedValue([unleash(false), legacy]);
    await browseGems(client);
    fireEvent.change(screen.getByLabelText("Search gems for Main"), {
      target: { value: "awakened" },
    });
    expect(screen.getByText("No matching gems.").tagName).toBe("P");
    fireEvent.click(screen.getByRole("checkbox", { name: "Show legacy gems:" }));
    await vi.waitFor(() => {
      expect(gemNames()).toHaveLength(1);
    });
    expect(gemNames()[0]).toContain("Awakened Cold Penetration");
  });

  it("sends no ids when the typed name differs from the picked gem", async () => {
    const client = await openBrowser();
    const addGem = vi.spyOn(client, "addGem");
    fireEvent.click(within(gemList()).getByRole("button", { name: /^Arc/u }));
    fireEvent.change(screen.getByLabelText("Gem name for Main"), { target: { value: "Custom" } });
    fireEvent.click(screen.getByRole("button", { name: "+ Add Gem" }));
    await vi.waitFor(() => {
      expect(addGem).toHaveBeenCalledWith({ groupIndex: 0, nameSpec: "Custom" });
    });
  });
});
