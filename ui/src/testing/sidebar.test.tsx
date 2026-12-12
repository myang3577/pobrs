// DOM queries give null for a missing element.
/* oxlint-disable unicorn/no-null */

import {
  POE1_XML,
  POE2_XML,
  currentBuild,
  evaluatedBuild,
  openConfigTab,
  openTab,
  renderLoadedPoe1,
  statValues,
} from "./test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import type { BuildView } from "../backend/types";
import { Sidebar } from "../sidebar/Sidebar";
import { createElement } from "react";
import { snapshotStats } from "../state/use-baseline-comparison";

function renderSidebar(build: BuildView): HTMLElement {
  render(createElement(Sidebar, { build, game: build.game }));
  return screen.getByRole("complementary", { name: "Build stats" });
}

function sidebarRegion(): HTMLElement {
  return screen.getByRole("complementary", { name: "Build stats" });
}

describe("sidebar sections", () => {
  it("groups PoE 1 stats into PoB sections", async () => {
    const sidebar = renderSidebar(await evaluatedBuild(POE1_XML));
    const titles = within(sidebar)
      .getAllByRole("region")
      .map((section) => section.getAttribute("aria-label"));
    const values = statValues(sidebar);

    expect(titles).toStrictEqual([
      "Offence",
      "Attributes",
      "Survivability",
      "Pools",
      "Defences",
      "Resistances",
      "Full DPS",
    ]);
    expect(values).toMatchObject({
      "Chaos Max Hit": "8,500",
      "Cold Max Hit": "14,000",
      "Fire Max Hit": "14,000",
      "Ignite DPS": "3,200",
      "Lightning Max Hit": "14,000",
      "Phys Max Hit": "9,800",
      "Spell Block Chance": "20%",
      "Total Life": "4,210",
      "Total Mana": "780",
      "Unreserved Life": "3,800",
      "Unreserved Mana": "480",
    });
    expect(values).not.toHaveProperty("Bleed DPS");
    expect(values).not.toHaveProperty("Total Spirit");
  });

  it("shows Spirit and Deflection for PoE 2 only", async () => {
    const values = statValues(renderSidebar(await evaluatedBuild(POE2_XML)));

    expect(values).toMatchObject({ "Deflect Chance": "12%", "Total Spirit": "100" });
    expect(values).not.toHaveProperty("Spell Block Chance");
    expect(values).not.toHaveProperty("Ignite DPS");
  });

  it("shows the overcap of a resistance", async () => {
    const sidebar = renderSidebar(await evaluatedBuild(POE1_XML));

    expect(statValues(sidebar)).toMatchObject({
      "Chaos Resistance": "-30%",
      "Cold Resistance": "75%",
      "Fire Resistance": "75% (+12%)",
    });
  });
});

describe("sidebar non-finite stats", () => {
  it("shows the transition of a stat that went from 50,000 to infinite", async () => {
    const build = await evaluatedBuild(POE1_XML);
    const pinned = snapshotStats({ ...build, non_finite_stats: {}, stats: { TotalEHP: 50_000 } });
    const { TotalEHP: _finite, ...rest } = build.stats;
    const rows = build.sidebar.player.flatMap(({ blocks }) => blocks.flat());
    const pool = rows
      .filter(({ key }) => key === "TotalEHP")
      .map((row) => Object.assign(structuredClone(row), { text: "inf" }));
    const sidebar = { ...build.sidebar, player: [{ blocks: [pool], title: "Survivability" }] };
    const infinite: BuildView = {
      ...build,
      non_finite_stats: { TotalEHP: "inf" },
      sidebar,
      stats: rest,
    };
    render(createElement(Sidebar, { baseline: pinned, build: infinite, game: build.game }));

    expect(statValues(sidebarRegion())["Effective Hit Pool"]).toBe("inf50,000 → inf");
  });
});

function selectedTab(): string | null {
  return screen.getByRole("tab", { selected: true }).textContent;
}

async function breakdownTitle(): Promise<string | null> {
  const panel = await screen.findByRole("region", { name: "Stat Breakdown" });
  return within(panel).getByRole("heading", { level: 3 }).textContent;
}

function sidebarButton(name: string): HTMLElement {
  return within(sidebarRegion()).getByRole("button", { name });
}

/** Each sidebar row with whether it is a button. */
function rowButtons(): (readonly [string, boolean])[] {
  return [...sidebarRegion().querySelectorAll<HTMLElement>(".stat-row")].map((row) => [
    row.dataset["stat"] ?? "",
    row.querySelector("button") !== null,
  ]);
}

async function setupAlternateCalcsSkill(): Promise<Awaited<ReturnType<typeof renderLoadedPoe1>>> {
  const client = await renderLoadedPoe1();
  await client.addSkillGroup("Spells", "Body Armour");
  await client.addGem({
    gemId: "Gems/Fireball",
    groupIndex: 1,
    level: 20,
    nameSpec: "Fireball",
    quality: 0,
    skillId: "Fireball",
  });
  openTab("Skills");
  fireEvent.change(screen.getByLabelText("New group label"), { target: { value: "Extra" } });
  fireEvent.click(screen.getByRole("button", { name: "+ Add Skill Group" }));
  await screen.findByLabelText("Enable skill group Extra");
  openTab("Calcs");
  return client;
}

describe("sidebar stat breakdown navigation", () => {
  it("makes exactly the rows of stats with a breakdown clickable", async () => {
    const client = await renderLoadedPoe1();
    const build = await currentBuild(client);
    const supported = new Set(build.supported_breakdown_stats);
    const rows = rowButtons();

    expect(rows).toStrictEqual(rows.map(([stat]) => [stat, supported.has(stat)]));
    expect(rows.some(([, clickable]) => clickable)).toBe(true);
  });

  it("opens the Calcs tab with the breakdown of the clicked stat", async () => {
    await renderLoadedPoe1();
    openTab("Tree");

    fireEvent.click(sidebarButton("Total Life"));
    expect(selectedTab()).toBe("Calcs");
    await expect(breakdownTitle()).resolves.toBe("Life");
    expect(sidebarButton("Total Life").getAttribute("aria-pressed")).toBe("true");
    fireEvent.click(sidebarButton("Armour"));
    await expect(breakdownTitle()).resolves.toBe("Armour");
  });

  it("keeps the selected stat when the user returns to the Calcs tab", async () => {
    await renderLoadedPoe1();
    fireEvent.click(sidebarButton("Armour"));
    await breakdownTitle();

    openTab("Items");
    expect(sidebarButton("Armour").getAttribute("aria-pressed")).toBe("false");
    openTab("Calcs");
    await expect(breakdownTitle()).resolves.toBe("Armour");
  });

  it("resets Calcs to Main Skill when clicking a sidebar stat while inspecting another group", async () => {
    const client = await setupAlternateCalcsSkill();
    const picker = screen.getByLabelText<HTMLSelectElement>("Calcs skill group");
    fireEvent.change(picker, { target: { value: "1" } });
    await vi.waitFor(() => {
      const section = screen.getByRole("region", { name: "Skill Hit Damage" });
      expect(section.textContent).not.toContain("125,430.5");
    });

    const spy = vi.spyOn(client, "getStatBreakdown");
    fireEvent.click(sidebarButton("Hit DPS"));

    expect(picker.value).toBe("main");
    await expect(breakdownTitle()).resolves.toBe("Total DPS (TotalDPS)");
    expect(spy).toHaveBeenCalledWith("TotalDPS", undefined);
    expect(screen.getByRole("region", { name: "Stat Breakdown" }).textContent).toContain(
      "125,430.5",
    );
  });
});

describe("sidebar persistent buff toggles", () => {
  it("recalculates the build when a buff group is toggled in the app", async () => {
    const client = await renderLoadedPoe1();
    await client.addSkillGroup("Heralds", null);
    await client.addGem({
      gemId: "Gems/HeraldOfAsh",
      groupIndex: 1,
      level: 20,
      nameSpec: "Herald of Ash",
      quality: 0,
      skillId: "HeraldOfAsh",
    });
    // A UI edit refreshes the build view with the new group.
    await openConfigTab();
    fireEvent.click(screen.getByLabelText("Do you have Onslaught?"));
    const toggle = await screen.findByLabelText<HTMLInputElement>("Toggle Heralds");
    expect(toggle.checked).toBe(true);

    fireEvent.click(toggle);

    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.skills.map((entry) => entry.enabled)).toStrictEqual([true, false]);
      expect(screen.getByLabelText<HTMLInputElement>("Toggle Heralds").checked).toBe(false);
    });
  });
});
