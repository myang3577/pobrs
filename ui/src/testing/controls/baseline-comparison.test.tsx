// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Indexes, zero, one, and geometry or format values read clearer as literals.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import {
  POE1_XML,
  POE2_XML,
  currentBuild,
  findHeader,
  importBuild,
  inspectorStatNames,
  loadData,
  openTab,
  renderApp,
} from "../test-support";
import { calcRows, changedRows } from "../../tabs/calcs/calc-rows";
import { describe, expect, it } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import { plainStat, statDelta } from "../../stats/stat-delta";
import type { BuildView } from "../../backend/types";
import { createMockClient } from "../../backend/mock-backend";
import { snapshotStats } from "../../state/use-baseline-comparison";

async function openLoadedBuild(): Promise<void> {
  await renderApp();
  await loadData("PoE 1");
  await importBuild(POE1_XML);
}

function sidebar(): HTMLElement {
  return screen.getByRole("complementary", { name: "Build stats" });
}

function click(name: string): void {
  fireEvent.click(screen.getByRole("button", { name }));
}

/** Text of the change badge of a sidebar stat. `undefined` when the stat shows no change. */
function sidebarDelta(label: string): string | undefined {
  const row = [...sidebar().querySelectorAll(".stat-row")].find(
    (entry) => entry.querySelector("dt")?.textContent === label,
  );
  return row?.querySelector(".stat-delta")?.textContent ?? undefined;
}

async function raiseLifeWithOakBandit(): Promise<void> {
  openTab("Config");
  fireEvent.change(screen.getByLabelText("Bandit quest"), { target: { value: "Oak" } });
  await screen.findByText("Comparing vs Marauder / Juggernaut · Lv 90");
  await within(sidebar()).findByText("+40 (+1%)");
}

describe("baseline comparison", () => {
  it("offers Pin Baseline for the startup build and an imported build", async () => {
    await renderApp();
    expect(screen.getByRole("button", { name: "Pin Baseline" })).toBeInstanceOf(HTMLElement);

    await importBuild(POE1_XML);
    expect(screen.getByRole("button", { name: "Pin Baseline" })).toBeInstanceOf(HTMLElement);
  });

  it("shows no change right after pinning", async () => {
    await openLoadedBuild();
    click("Pin Baseline");

    expect(screen.getByText("Comparing vs Marauder / Juggernaut · Lv 90")).toBeInstanceOf(
      HTMLElement,
    );
    expect(screen.queryByRole("button", { name: "Pin Baseline" })).toBeNull();
    expect(sidebar().querySelector(".stat-delta")).toBeNull();
  });

  it("shows change badges in the sidebar and the Calcs tab after an edit", async () => {
    await openLoadedBuild();
    click("Pin Baseline");
    await raiseLifeWithOakBandit();

    expect(sidebarDelta("Total Life")).toBe("+40 (+1%)");
    const lifeBadge = sidebar().querySelector<HTMLElement>('[data-stat="Life"] .stat-delta');
    expect(lifeBadge?.dataset["direction"]).toBe("positive");
    expect(sidebarDelta("Armour")).toBeUndefined();

    openTab("Calcs");
    const card = screen.getByRole("region", { name: "Defence and Mitigation card" });
    expect(within(card).getByText("+40 (+1%)")).toBeInstanceOf(HTMLElement);
    const inspector = screen.getByRole("region", { name: "All Calculated Stats" });
    const lifeRow = within(inspector).getByRole("row", { name: /^Life number/u });
    expect(within(lifeRow).getByText("+40 (+1%)")).toBeInstanceOf(HTMLElement);
  });

  it("filters the calculated stats to the changed ones", async () => {
    await openLoadedBuild();
    click("Pin Baseline");
    await raiseLifeWithOakBandit();
    openTab("Calcs");

    const all = inspectorStatNames().length;
    fireEvent.click(screen.getByRole("checkbox", { name: "Changed only" }));
    const changed = inspectorStatNames();

    expect(changed.length).toBeLessThan(all);
    expect(changed).toContain("Life");
    expect(changed).not.toContain("Armour");
  });

  it("re-pins the current stats as the new baseline", async () => {
    await openLoadedBuild();
    click("Pin Baseline");
    await raiseLifeWithOakBandit();

    click("Re-pin");

    expect(sidebarDelta("Total Life")).toBeUndefined();
    expect(sidebar().querySelector(".stat-delta")).toBeNull();
  });

  it("clears the baseline and hides the badges and the filter", async () => {
    await openLoadedBuild();
    click("Pin Baseline");
    await raiseLifeWithOakBandit();
    openTab("Calcs");
    fireEvent.click(screen.getByRole("checkbox", { name: "Changed only" }));

    click("Clear");

    expect(screen.getByRole("button", { name: "Pin Baseline" })).toBeInstanceOf(HTMLElement);
    expect(screen.queryByText(/Comparing vs/u)).toBeNull();
    expect(sidebar().querySelector(".stat-delta")).toBeNull();
    expect(screen.queryByRole("checkbox", { name: "Changed only" })).toBeNull();
    expect(inspectorStatNames()).toContain("Armour");
  });

  it("drops the baseline when the game switches", async () => {
    await openLoadedBuild();
    click("Pin Baseline");

    click("PoE 2");
    click("Discard changes");
    await findHeader({ className: "Warrior", level: 1 });
    click("PoE 1");

    await screen.findByRole("button", { name: "Pin Baseline" });
    expect(screen.queryByText(/Comparing vs/u)).toBeNull();
  });

  it("preserves non-finite baseline values and shows finite transitions in Changed only", async () => {
    const client = createMockClient();
    await client.importBuild(POE1_XML);
    const build = await currentBuild(client);
    const pinned = snapshotStats({
      ...build,
      non_finite_stats: { TotalEHP: "inf" },
      stats: { Life: 100, Mana: 80, NowInfinite: 7 },
    });

    expect(pinned["TotalEHP"]).toBe(Number.POSITIVE_INFINITY);
    const expected = { direction: "neutral", text: "∞ → 50,000" };
    expect(statDelta({ TotalEHP: 50_000 }, pinned, plainStat("TotalEHP"))).toStrictEqual(expected);

    const after = {
      ...build,
      non_finite_stats: { NowInfinite: "-inf" },
      stats: { Life: 100, Mana: 80, TotalEHP: 50_000 },
    } satisfies Partial<BuildView>;
    const changed = changedRows(calcRows(after, pinned));
    expect(changed.map((row) => row.name)).toStrictEqual(["TotalEHP", "NowInfinite"]);
    expect(changed.map((row) => row.delta?.text)).toStrictEqual(["∞ → 50,000", "7 → -∞"]);
    expect(changed.every((row) => row.delta?.direction === "neutral")).toBe(true);
  });

  it("shows finite and non-finite transitions of an IPC-shaped build", async () => {
    const client = createMockClient();
    await client.importBuild(POE1_XML);
    const build = await currentBuild(client);
    // The IPC never sends `null`: `stats` holds finite numbers, and the kinds go in a map.
    const infinite: BuildView = {
      ...build,
      non_finite_stats: { TotalEHP: "inf" },
      stats: { Life: 100 },
    };
    const finite: BuildView = {
      ...build,
      non_finite_stats: {},
      stats: { Life: 100, TotalEHP: 50_000 },
    };

    const fromInfinite = changedRows(calcRows(finite, snapshotStats(infinite), true));
    expect(fromInfinite.map((row) => [row.name, row.value, row.delta?.text])).toStrictEqual([
      ["TotalEHP", "50,000", "∞ → 50,000"],
    ]);

    const pinned = snapshotStats(finite);
    const toInfinite = calcRows(infinite, pinned, true);
    expect(toInfinite.find((row) => row.name === "TotalEHP")?.value).toBe("∞");
    const changed = changedRows(toInfinite);
    expect(changed.map((row) => [row.name, row.delta?.text])).toStrictEqual([
      ["TotalEHP", "50,000 → ∞"],
    ]);
    expect(calcRows(infinite, pinned).map((row) => row.name)).toContain("TotalEHP");
    expect(changed.every((row) => row.delta?.direction === "neutral")).toBe(true);
  });

  it("lists removed stats only in Changed only", async () => {
    const client = createMockClient();
    await client.importBuild(POE1_XML);
    const build = await currentBuild(client);
    const pinned = snapshotStats({ ...build, stats: { Life: 100, RemovedDps: 2500 } });
    const after = { ...build, stats: { Life: 100 } };

    expect(calcRows(after, pinned).map((row) => row.name)).not.toContain("RemovedDps");
    const changed = changedRows(calcRows(after, pinned, true));
    const [removed] = changed;
    expect(changed.map((row) => row.name)).toStrictEqual(["RemovedDps"]);
    expect(removed?.value).toBe("—");
    expect(removed?.delta).toStrictEqual({ direction: "negative", text: "-2,500 (-100%)" });
  });
});

async function saveCurrentBuildAs(name: string): Promise<void> {
  click("Builds");
  const dialog = await screen.findByRole("dialog", { name: "Saved builds" });
  fireEvent.change(within(dialog).getByLabelText("Build name"), { target: { value: name } });
  fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
  await within(dialog).findByText("(active)");
  fireEvent.click(within(dialog).getByRole("button", { name: "Close" }));
}

describe("baseline comparison against saved builds", () => {
  it("compares against a saved build without altering the active build or dirty state", async () => {
    const client = await renderApp();
    await loadData("PoE 1");
    await importBuild(POE1_XML);
    await saveCurrentBuildAs("SavedBase");

    // Edit active build (+40 Life via Oak) so it becomes dirty and diverges from SavedBase.
    openTab("Config");
    fireEvent.change(screen.getByLabelText("Bandit quest"), { target: { value: "Oak" } });
    await screen.findByText("Unsaved changes");

    const picker = screen.getByLabelText<HTMLSelectElement>("Compare against saved build");
    await within(picker).findByRole("option", { name: "SavedBase" });
    fireEvent.change(picker, { target: { value: "SavedBase" } });

    await screen.findByText("Comparing vs Saved: SavedBase · Marauder / Juggernaut · Lv 90");
    await within(sidebar()).findByText("+40 (+1%)");
    expect(screen.getByText("Unsaved changes")).toBeInstanceOf(HTMLElement);
    const active = await currentBuild(client);
    expect([active.is_dirty, active.active_build_name]).toStrictEqual([true, "SavedBase"]);
  });

  it("shows an error when picking a saved build of the other game", async () => {
    await renderApp();
    await loadData("PoE 1");
    await loadData("PoE 2");
    await importBuild(POE2_XML);
    await saveCurrentBuildAs("Sorc");

    await importBuild(POE1_XML);
    const picker = screen.getByLabelText<HTMLSelectElement>("Compare against saved build");
    await within(picker).findByRole("option", { name: "Sorc" });
    fireEvent.change(picker, { target: { value: "Sorc" } });

    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toBe("Sorc is a PoE 2 build. Switch game to compare.");
    expect(screen.queryByText(/Comparing vs/u)).toBeNull();
  });
});
