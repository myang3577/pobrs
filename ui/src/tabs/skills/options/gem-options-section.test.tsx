// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Levels read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Sets and destructured tuples are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { currentBuild, openTab, renderLoadedPoe1 } from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen } from "@testing-library/react";
import type { GemOptions } from "../../../backend/types/gems";
import type { IpcClient } from "../../../backend/types";

/** The Gem Options of the build of `client`. */
async function gemOptions(client: Readonly<IpcClient>): Promise<GemOptions> {
  const build = await currentBuild(client);
  return build.gem_options;
}

/** Waits until the build has `patch` in its Gem Options. */
async function saved(
  client: Readonly<IpcClient>,
  patch: Readonly<Partial<GemOptions>>,
): Promise<void> {
  await vi.waitFor(async () => {
    await expect(gemOptions(client)).resolves.toMatchObject(patch);
  });
}

/** The quality of the gem named `name` of the first group. */
async function gemQuality(
  client: Readonly<IpcClient>,
  name: string,
): Promise<number | null | undefined> {
  const build = await currentBuild(client);
  const gem = build.skills[0]?.gems.find((each) => each.name_spec === name);
  return gem?.quality;
}

describe("gem options section", () => {
  it("renders 5 vertical rows with colons, no visible Sort stat label, and saves PoE 1 choices", async () => {
    const client = await renderLoadedPoe1();
    openTab("Skills");
    const section = screen.getByRole("region", { name: "Gem Options" });
    const labels = [...section.querySelectorAll(".gem-options-label")].map(
      (label) => label.textContent,
    );
    expect(labels).toStrictEqual([
      "Sort gems by DPS:",
      "Default gem level:",
      "Default gem quality:",
      "Show support gems:",
      "Show legacy gems:",
    ]);
    expect(screen.queryByText("Sort stat")).toBeNull();

    const level = screen.getByRole<HTMLSelectElement>("combobox", { name: "Default gem level:" });
    expect([...level.options].map((option) => option.text)).toStrictEqual([
      "Normal Maximum",
      "Corrupted Maximum",
      "Awakened Maximum",
      "Match Character Level",
      "Level 1",
    ]);
    fireEvent.change(level, { target: { value: "levelOne" } });
    await saved(client, { default_gem_level: "levelOne" });
    fireEvent.change(screen.getByLabelText("Sort stat"), { target: { value: "TotalEHP" } });
    await saved(client, { sort_gems_by_dps_field: "TotalEHP" });
    fireEvent.change(screen.getByLabelText("Show support gems:"), {
      target: { value: "EXCEPTIONAL" },
    });
    await saved(client, { show_support_gem_types: "EXCEPTIONAL" });
    fireEvent.click(screen.getByRole("checkbox", { name: "Show legacy gems:" }));
    await saved(client, { show_legacy_gems: true });
    const quality = screen.getByLabelText("Default gem quality:");
    fireEvent.change(quality, { target: { value: "40" } });
    fireEvent.keyDown(quality, { key: "Enter" });
    await vi.waitFor(async () => {
      await expect(gemOptions(client)).resolves.toStrictEqual({
        default_gem_level: "levelOne",
        default_gem_quality: 23,
        show_legacy_gems: true,
        show_support_gem_types: "EXCEPTIONAL",
        sort_gems_by_dps: true,
        sort_gems_by_dps_field: "TotalEHP",
      });
    });
  });

  it("adds a gem at the default quality of the build", async () => {
    const client = await renderLoadedPoe1();
    openTab("Skills");
    const quality = screen.getByLabelText("Default gem quality:");
    fireEvent.change(quality, { target: { value: "20" } });
    fireEvent.blur(quality);
    await saved(client, { default_gem_quality: 20 });
    const gemName = screen.getByRole("combobox", { name: "Gem name for Main" });
    fireEvent.focus(gemName);
    fireEvent.change(gemName, { target: { value: "Arc" } });
    fireEvent.keyDown(gemName, { key: "Enter" });
    await vi.waitFor(async () => {
      await expect(gemQuality(client, "Arc")).resolves.toBe(20);
    });
  });
});
