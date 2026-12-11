// The stat values of the fixtures read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Mock callbacks are mutable types that the rule rejects.

import type {
  BuildView,
  CalcsInspectView,
  CalcsSkillTarget,
  StatBreakdown,
} from "../../../backend/types";
import {
  CalcsTabHarness,
  POE1_XML,
  createDeferred,
  evaluatedBuild,
  stubInspection,
} from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import type { JSX } from "react";

type GetBreakdown = (stat: string, target?: CalcsSkillTarget) => Promise<StatBreakdown | undefined>;
type Inspect = (target: CalcsSkillTarget) => Promise<CalcsInspectView>;

const MODE = "Calculation mode";
const MINION = "Show minion stats";

async function noBreakdown(): Promise<undefined> {
  await Promise.resolve();
}

function tab(build: BuildView, getStatBreakdown: GetBreakdown, sidebarClicks = 0): JSX.Element {
  return (
    <CalcsTabHarness
      build={build}
      buildRevision={1}
      getStatBreakdown={getStatBreakdown}
      targetResetCount={sidebarClicks}
    />
  );
}

function selectMode(value: string): void {
  fireEvent.change(screen.getByLabelText(MODE), { target: { value } });
}

/** Selects the Unbuffed mode, and opens the breakdown of Armour in the list of all stats. */
async function openUnbuffedArmour(): Promise<void> {
  selectMode("unbuffed");
  const inspector = await screen.findByRole("region", { name: "All Calculated Stats" });
  fireEvent.click(within(inspector).getByRole("button", { name: "Armour" }));
}

describe("calcs tab mode and breakdowns", () => {
  it("opens the breakdown of a stat in the mode of the tab", async () => {
    const getStatBreakdown = vi.fn<GetBreakdown>(noBreakdown);
    render(tab(await evaluatedBuild(POE1_XML), getStatBreakdown));
    await openUnbuffedArmour();
    expect(getStatBreakdown).toHaveBeenLastCalledWith("Armour", { mode: "unbuffed" });
    selectMode("combat");
    expect(getStatBreakdown).toHaveBeenLastCalledWith("Armour", { mode: "combat" });
  });

  it("opens the breakdown of a sidebar stat in Effective DPS", async () => {
    const build = await evaluatedBuild(POE1_XML);
    const getStatBreakdown = vi.fn<GetBreakdown>(noBreakdown);
    const { rerender } = render(tab(build, getStatBreakdown));
    await openUnbuffedArmour();
    rerender(tab(build, getStatBreakdown, 1));
    expect(screen.getByLabelText<HTMLSelectElement>(MODE).value).toBe("effective");
    expect(getStatBreakdown.mock.lastCall).toStrictEqual(["Armour", undefined]);
  });
});

async function minionTab(inspectCalcs: Inspect): Promise<HTMLElement> {
  const build = await evaluatedBuild(POE1_XML);
  render(
    <CalcsTabHarness
      build={build}
      buildRevision={1}
      getStatBreakdown={noBreakdown}
      inspectCalcs={inspectCalcs}
    />,
  );
  return screen.findByLabelText(MINION);
}

async function minionView(hasMinion: boolean): Promise<CalcsInspectView> {
  return { ...stubInspection(await evaluatedBuild(POE1_XML), 1), has_minion: hasMinion };
}

/** Whether the minion option is on the page and has the focus. */
function optionHasFocus(): boolean {
  return document.activeElement === screen.queryByLabelText(MINION);
}

describe("calcs tab minion option", () => {
  it("keeps the focus while the tab loads the minion", async () => {
    const pending = createDeferred<CalcsInspectView>();
    const inspectCalcs = vi
      .fn<Inspect>()
      .mockResolvedValueOnce(await minionView(true))
      .mockImplementationOnce(async () => pending.promise);
    const option = await minionTab(inspectCalcs);
    option.focus();
    fireEvent.click(option);
    expect(screen.getByRole("status").textContent).toBe("Calculating…");
    expect(optionHasFocus()).toBe(true);

    pending.resolve(await minionView(true));
    await vi.waitFor(() => {
      expect(screen.queryByRole("status")).toBeNull();
    });
    expect(optionHasFocus()).toBe(true);
  });

  it("stays on the page after an error", async () => {
    const inspectCalcs = vi
      .fn<Inspect>()
      .mockResolvedValueOnce(await minionView(true))
      .mockRejectedValueOnce(new Error("no minion"));
    const option = await minionTab(inspectCalcs);
    option.focus();
    fireEvent.click(option);
    await screen.findByText("no minion");
    expect(optionHasFocus()).toBe(true);
  });

  it("goes away with a skill that has no minion", async () => {
    const inspectCalcs = vi
      .fn<Inspect>()
      .mockResolvedValueOnce(await minionView(true))
      .mockResolvedValueOnce(await minionView(false));
    await minionTab(inspectCalcs);
    fireEvent.change(screen.getByLabelText("Calcs skill group"), { target: { value: "0" } });
    expect(screen.queryByLabelText(MINION)).toBeNull();
  });
});
