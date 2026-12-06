// Indexes, numeric fixture values, and test step sequences read clearer inline.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */

// Breakdown payloads use null for Rust Option::None.
/* oxlint-disable unicorn/no-null */

import type { BuildView, StatBreakdown } from "../../backend/types";
import {
  CalcsTabHarness,
  POE1_XML,
  POE2_XML,
  currentBuild,
  evaluatedBuild,
} from "../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { StatBreakdownPanel } from "./StatBreakdownPanel";
import { createMockClient } from "../../backend/mock-backend";
import { parseOptionalStatBreakdown } from "../../backend/validate/build-view";

const CI_BREAKDOWN: StatBreakdown = {
  base_total: 0,
  entries: [
    {
      mod_name: "Life",
      mod_type: "OVERRIDE",
      primary: true,
      source: "Chaos Inoculation",
      value: 1,
    },
  ],
  final_value: 1,
  inc_total: 0,
  more_mult: 1,
  override_value: 1,
  post_scaling_total: 0,
  stat_key: "Life",
};

function buildWithLife(build: BuildView, life: number): BuildView {
  return { ...build, stats: { ...build.stats, Life: life } };
}

async function loadedMockBuild(xml: string): Promise<{
  readonly build: BuildView;
  readonly getStatBreakdown: (stat: string) => Promise<StatBreakdown | undefined>;
}> {
  const client = createMockClient();
  await client.loadGameData("poe1", "/data");
  await client.loadGameData("poe2", "/data");
  await client.importBuild(xml);
  const build = await currentBuild(client);
  return {
    build,
    getStatBreakdown: async (stat: string) => client.getStatBreakdown(stat),
  };
}

describe("calcs stat breakdown", () => {
  it("opens breakdown from a calc card row with Base/Inc/More summary and sources", async () => {
    const { build, getStatBreakdown } = await loadedMockBuild(POE1_XML);
    render(<CalcsTabHarness build={build} buildRevision={1} getStatBreakdown={getStatBreakdown} />);

    const defence = within(screen.getByRole("region", { name: "Defence and Mitigation card" }));
    const lifeButton = defence.getByRole("button", { name: "Life" });
    expect(lifeButton.getAttribute("aria-pressed")).toBe("false");

    fireEvent.click(lifeButton);
    expect(lifeButton.getAttribute("aria-pressed")).toBe("true");

    const panel = await screen.findByRole("region", { name: "Stat Breakdown" });
    const summary = await within(panel).findByLabelText("Breakdown formula summary");
    expect(summary.textContent).toMatch(/Base.*Increased.*More/u);
    expect(panel.textContent).toContain("Tree:Heart of the Warrior");
    expect(panel.textContent).toContain("Item:Doom Bite — Steel Ring");
  });

  it("opens breakdown from StatInspector, shows supporting rows, and closes cleanly", async () => {
    const { build, getStatBreakdown } = await loadedMockBuild(POE1_XML);
    render(<CalcsTabHarness build={build} buildRevision={1} getStatBreakdown={getStatBreakdown} />);

    const inspector = within(screen.getByRole("region", { name: "All Calculated Stats" }));
    expect([
      inspector.queryByRole("button", { name: "FireResistOverCap" }),
      inspector.queryByRole("button", { name: "ChaosInoculation" }),
    ]).toStrictEqual([null, null]);

    fireEvent.click(inspector.getByRole("button", { name: "FireResist" }));

    const panel = await screen.findByRole("region", { name: "Stat Breakdown" });
    await within(panel).findByText("Supporting contributors");
    expect(panel.textContent).toContain("FireResistMax");
    expect(panel.textContent).toContain("Tree:Diamond Skin");

    fireEvent.click(within(panel).getByRole("button", { name: "Close stat breakdown" }));
    expect(screen.queryByRole("region", { name: "Stat Breakdown" })).toBeNull();
  });

  it("refreshes the open breakdown automatically when the build changes", async () => {
    const build = await evaluatedBuild(POE1_XML);
    const getStatBreakdown = vi
      .fn<(stat: string) => Promise<StatBreakdown | undefined>>()
      .mockResolvedValueOnce({
        base_total: 100,
        entries: [
          { mod_name: "Life", mod_type: "BASE", primary: true, source: "Base", value: 100 },
        ],
        final_value: 100,
        inc_total: 0,
        more_mult: 1,
        override_value: null,
        post_scaling_total: 0,
        stat_key: "Life",
      })
      .mockResolvedValueOnce({
        base_total: 250,
        entries: [
          {
            mod_name: "Life",
            mod_type: "BASE",
            primary: true,
            source: "Item:Kaom's Heart",
            value: 250,
          },
        ],
        final_value: 250,
        inc_total: 0,
        more_mult: 1,
        override_value: null,
        post_scaling_total: 0,
        stat_key: "Life",
      });

    const { rerender } = render(
      <CalcsTabHarness build={build} buildRevision={1} getStatBreakdown={getStatBreakdown} />,
    );
    const defence = within(screen.getByRole("region", { name: "Defence and Mitigation card" }));
    fireEvent.click(defence.getByRole("button", { name: "Life" }));

    const panel = within(await screen.findByRole("region", { name: "Stat Breakdown" }));
    await expect(panel.findByText("+100")).resolves.toBeInstanceOf(HTMLElement);

    rerender(
      <CalcsTabHarness
        build={buildWithLife(build, 250)}
        buildRevision={2}
        getStatBreakdown={getStatBreakdown}
      />,
    );

    await expect(panel.findByText("Item:Kaom's Heart")).resolves.toBeInstanceOf(HTMLElement);
    expect(getStatBreakdown).toHaveBeenCalledTimes(2);
  });

  it("highlights PoE 2 supported breakdown stats accurately", async () => {
    const { build, getStatBreakdown } = await loadedMockBuild(POE2_XML);
    render(<CalcsTabHarness build={build} buildRevision={1} getStatBreakdown={getStatBreakdown} />);

    const defence = within(screen.getByRole("region", { name: "Defence and Mitigation card" }));
    fireEvent.click(defence.getByRole("button", { name: "Spirit" }));

    const panel = within(await screen.findByRole("region", { name: "Stat Breakdown" }));
    await expect(panel.findByText("100")).resolves.toBeInstanceOf(HTMLElement);
    expect(defence.queryByRole("button", { name: "Spell Block Chance" })).toBeNull();
  });

  it("renders override, error, and unsupported states in StatBreakdownPanel", () => {
    const onClose = vi.fn<() => void>();
    const { rerender } = render(
      <StatBreakdownPanel
        statKey="Life"
        status="ready"
        breakdown={CI_BREAKDOWN}
        onClose={onClose}
      />,
    );
    expect(screen.getByText("Chaos Inoculation")).toBeInstanceOf(HTMLElement);
    expect(screen.getByText("= 1")).toBeInstanceOf(HTMLElement);

    rerender(
      <StatBreakdownPanel
        statKey="Life"
        status="error"
        breakdown={undefined}
        error="engine failed"
        onClose={onClose}
      />,
    );
    expect(screen.getByRole("alert").textContent).toBe("engine failed");

    rerender(
      <StatBreakdownPanel
        statKey="UnknownStat"
        status="ready"
        breakdown={undefined}
        onClose={onClose}
      />,
    );
    expect(screen.getByText("No modifier breakdown available for UnknownStat.")).toBeInstanceOf(
      HTMLElement,
    );
  });

  it("validates get_stat_breakdown IPC payloads and rejects malformed entries", () => {
    expect(parseOptionalStatBreakdown(null, "get_stat_breakdown")).toBeUndefined();
    const valid = parseOptionalStatBreakdown(
      {
        base_total: 50,
        entries: [
          { mod_name: "Str", mod_type: "BASE", primary: true, source: "Tree:Brute", value: 10 },
        ],
        final_value: 50,
        inc_total: 0,
        more_mult: 1,
        override_value: null,
        post_scaling_total: 0,
        stat_key: "Str",
      },
      "get_stat_breakdown",
    );
    expect(valid?.entries[0]?.source).toBe("Tree:Brute");

    expect(() =>
      parseOptionalStatBreakdown(
        {
          base_total: 50,
          entries: [
            {
              mod_name: "Str",
              mod_type: "INVALID",
              primary: true,
              source: "Tree:Brute",
              value: 10,
            },
          ],
          final_value: 50,
          inc_total: 0,
          more_mult: 1,
          override_value: null,
          post_scaling_total: 0,
          stat_key: "Str",
        },
        "get_stat_breakdown",
      ),
    ).toThrow("expected 'entries[0].mod_type' to be a valid mod type");
  });
});
