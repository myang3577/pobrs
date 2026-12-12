// Fixture values read clearer inline.
/* oxlint-disable eslint/no-magic-numbers */

// Breakdown payloads use null for Rust Option::None.
/* oxlint-disable unicorn/no-null */

import { CalcsTabHarness, POE1_XML } from "../../testing/test-support";
import type { IpcClient, StatBreakdown } from "../../backend/types";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { StatBreakdownPanel } from "./StatBreakdownPanel";
import { createElement } from "react";
import { createMockClient } from "../../backend/mock-backend";

const BREAKDOWN: StatBreakdown = {
  base_total: 0,
  components: [
    { label: "Hit DPS", unit: "per_second", value: 12_500.5 },
    { detail: "Accuracy against evasion", label: "Hit chance", unit: "percent", value: 95 },
    { label: "Culling", unit: "multiplier", value: 1.1 },
    { label: "Skills", unit: "number", value: 2 },
  ],
  entries: [
    { mod_name: "Damage", mod_type: "INC", primary: true, source: "Tree:Notable", value: 20 },
  ],
  final_value: 12_500.5,
  inc_total: 20,
  more_mult: 1,
  override_value: null,
  post_scaling_total: 0,
  stat_key: "FullDPS",
};

function renderPanel(breakdown: StatBreakdown): void {
  render(
    createElement(StatBreakdownPanel, {
      breakdown,
      onClose: vi.fn<() => void>(),
      statKey: "FullDPS",
      status: "ready",
    }),
  );
}

function componentRows(): (string | null)[][] {
  const table = screen.getByRole("table", { name: "Formula components" });
  return within(table)
    .getAllByRole("row")
    .map((row) => [...row.querySelectorAll("th, td")].map((cell) => cell.textContent));
}

async function mockClientWithFullDps(): Promise<IpcClient> {
  const client = createMockClient();
  await client.loadGameData("poe1", "/data");
  await client.importBuild(POE1_XML, "new");
  return client;
}

describe("formula components", () => {
  it("renders each component in its unit with its detail", () => {
    renderPanel(BREAKDOWN);

    expect(componentRows()).toStrictEqual([
      ["Component", "Value", "Detail"],
      ["Hit DPS", "12,500.5/s", ""],
      ["Hit chance", "95%", "Accuracy against evasion"],
      ["Culling", "×1.1", ""],
      ["Skills", "2", ""],
    ]);
    expect(screen.getByText("Tree:Notable")).toBeInstanceOf(HTMLElement);
  });

  it("shows components without modifier entries", () => {
    renderPanel({ ...BREAKDOWN, entries: [] });

    expect(screen.getByRole("table", { name: "Formula components" })).toBeInstanceOf(HTMLElement);
    expect(screen.queryByText("No modifier entries recorded.")).toBeNull();
  });

  it("reports an empty breakdown without a components table", () => {
    renderPanel({ ...BREAKDOWN, components: [], entries: [] });

    expect(screen.queryByRole("table", { name: "Formula components" })).toBeNull();
    expect(screen.getByText("No modifier entries recorded.")).toBeInstanceOf(HTMLElement);
  });

  it("lists the Full DPS skills of the mock backend as components", async () => {
    const client = await mockClientWithFullDps();
    const build = await client.setSkillGroupFullDps(0, true);
    render(
      createElement(CalcsTabHarness, {
        build,
        buildRevision: 1,
        getStatBreakdown: async (stat: string) => client.getStatBreakdown(stat),
      }),
    );

    const offence = within(screen.getByRole("region", { name: "All Calculated Stats" }));
    fireEvent.click(offence.getByRole("button", { name: "FullDPS" }));
    const panel = within(await screen.findByRole("region", { name: "Stat Breakdown" }));
    const table = await panel.findByRole("table", { name: "Formula components" });
    expect(table.textContent).toContain("Cleave");
    expect(table.textContent).toContain("Main: 100.0%");
  });
});
