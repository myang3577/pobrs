// Test fixtures and sequential interaction steps read clearer inline.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers, unicorn/no-null */

import {
  CalcsTabHarness,
  POE1_XML,
  POE2_XML,
  createDeferred,
  evaluatedBuild,
} from "../../testing/test-support";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { StatBreakdown } from "../../backend/types";

function makeBreakdown(statKey: string, value: number, source: string): StatBreakdown {
  return {
    base_total: value,
    entries: [{ mod_name: statKey, mod_type: "BASE", primary: true, source, value }],
    final_value: value,
    inc_total: 0,
    more_mult: 1,
    override_value: null,
    post_scaling_total: 0,
    stat_key: statKey,
  };
}

async function openSpellBlockPanel(
  poe1: Awaited<ReturnType<typeof evaluatedBuild>>,
  getStatBreakdown: (stat: string) => Promise<StatBreakdown | undefined>,
): Promise<{
  readonly panelElement: HTMLElement;
  readonly rerender: ReturnType<typeof render>["rerender"];
}> {
  const { rerender } = render(
    <CalcsTabHarness build={poe1} buildRevision={1} getStatBreakdown={getStatBreakdown} />,
  );
  const defence = within(screen.getByRole("region", { name: "Defence and Mitigation card" }));
  fireEvent.click(defence.getByRole("button", { name: "Spell Block Chance" }));
  const panelElement = await screen.findByRole("region", { name: "Stat Breakdown" });
  return { panelElement, rerender };
}

describe("useStatBreakdown race guard, refresh, and game switch", () => {
  it("ignores stale responses that resolve after a newer stat request", async () => {
    const build = await evaluatedBuild(POE1_XML);
    const first = createDeferred<StatBreakdown | undefined>();
    const second = createDeferred<StatBreakdown | undefined>();
    const getStatBreakdown = vi
      .fn<(stat: string) => Promise<StatBreakdown | undefined>>()
      .mockImplementationOnce(async () => first.promise)
      .mockImplementationOnce(async () => second.promise);

    render(<CalcsTabHarness build={build} buildRevision={1} getStatBreakdown={getStatBreakdown} />);
    const defence = within(screen.getByRole("region", { name: "Defence and Mitigation card" }));
    fireEvent.click(defence.getByRole("button", { name: "Life" }));
    fireEvent.click(defence.getByRole("button", { name: "Armour" }));

    second.resolve(makeBreakdown("Armour", 5000, "Item:Plate"));
    const panel = within(await screen.findByRole("region", { name: "Stat Breakdown" }));
    await expect(panel.findByText("Item:Plate")).resolves.toBeInstanceOf(HTMLElement);

    // Resolve the earlier Life request after Armour has already rendered.
    first.resolve(makeBreakdown("Life", 100, "Stale:Life"));
    // Flush the stale response and every state update it could cause before asserting.
    await act(async () => {
      await first.promise;
    });
    expect(getStatBreakdown).toHaveBeenCalledTimes(2);
    expect([
      panel.getByText("Item:Plate").textContent,
      panel.queryByText("Stale:Life"),
    ]).toStrictEqual(["Item:Plate", null]);
  });

  it("keeps the previous breakdown visible with Updating while refreshing the same stat", async () => {
    const poe1 = await evaluatedBuild(POE1_XML);
    const refreshGate = createDeferred<StatBreakdown | undefined>();
    const getStatBreakdown = vi
      .fn<(stat: string) => Promise<StatBreakdown | undefined>>()
      .mockResolvedValueOnce(makeBreakdown("SpellBlockChance", 20, "Tree:Mystic Bulwark"))
      .mockImplementationOnce(async () => refreshGate.promise);

    const { panelElement, rerender } = await openSpellBlockPanel(poe1, getStatBreakdown);
    const panel = within(panelElement);
    await expect(panel.findByText("Tree:Mystic Bulwark")).resolves.toBeInstanceOf(HTMLElement);

    rerender(
      <CalcsTabHarness build={poe1} buildRevision={2} getStatBreakdown={getStatBreakdown} />,
    );
    expect([
      panel.getByText("Tree:Mystic Bulwark").textContent,
      panel.getByRole("status").textContent,
    ]).toStrictEqual(["Tree:Mystic Bulwark", "Updating…"]);

    refreshGate.resolve(makeBreakdown("SpellBlockChance", 35, "Tree:Safeguard"));
    await expect(panel.findByText("Tree:Safeguard")).resolves.toBeInstanceOf(HTMLElement);
    expect(panel.queryByText("Updating…")).toBeNull();
  });

  it("clears the selected stat when switching to a game that does not support it", async () => {
    const poe1 = await evaluatedBuild(POE1_XML);
    const poe2 = await evaluatedBuild(POE2_XML);
    const getStatBreakdown = vi
      .fn<(stat: string) => Promise<StatBreakdown | undefined>>()
      .mockResolvedValue(makeBreakdown("Spirit", 100, "Tree:Spirit"));
    const { rerender } = render(
      <CalcsTabHarness build={poe2} buildRevision={1} getStatBreakdown={getStatBreakdown} />,
    );
    const defence = within(screen.getByRole("region", { name: "Defence and Mitigation card" }));
    fireEvent.click(defence.getByRole("button", { name: "Spirit" }));
    await screen.findByRole("region", { name: "Stat Breakdown" });

    rerender(
      <CalcsTabHarness build={poe1} buildRevision={2} getStatBreakdown={getStatBreakdown} />,
    );
    expect(screen.queryByRole("region", { name: "Stat Breakdown" })).toBeNull();
    rerender(
      <CalcsTabHarness build={poe2} buildRevision={3} getStatBreakdown={getStatBreakdown} />,
    );
    expect(screen.queryByRole("region", { name: "Stat Breakdown" })).toBeNull();
  });
});
