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
import { fireEvent, render, screen } from "@testing-library/react";
import type { JSX } from "react";

type GetBreakdown = (stat: string, target?: CalcsSkillTarget) => Promise<StatBreakdown | undefined>;
type Inspect = (target: CalcsSkillTarget) => Promise<CalcsInspectView>;

const MODE = "Calculation Mode";
const MINION = "Show Minion Stats";

async function noBreakdown(): Promise<undefined> {
  await Promise.resolve();
}

function tab(params: {
  readonly build: BuildView;
  readonly getStatBreakdown: GetBreakdown;
  readonly sidebarClicks?: number;
  readonly selectedStat?: string;
}): JSX.Element {
  return (
    <CalcsTabHarness
      build={params.build}
      buildRevision={1}
      getStatBreakdown={params.getStatBreakdown}
      targetResetCount={params.sidebarClicks ?? 0}
      selectedStat={params.selectedStat}
    />
  );
}

function selectMode(value: string): void {
  fireEvent.change(screen.getByLabelText(MODE), { target: { value } });
}

describe("calcs tab mode and breakdowns", () => {
  it("opens the breakdown of a stat in the mode of the tab", async () => {
    const getStatBreakdown = vi.fn<GetBreakdown>(noBreakdown);
    render(
      tab({ build: await evaluatedBuild(POE1_XML), getStatBreakdown, selectedStat: "Armour" }),
    );
    selectMode("unbuffed");
    expect(getStatBreakdown).toHaveBeenLastCalledWith("Armour", { mode: "unbuffed" });
    selectMode("combat");
    expect(getStatBreakdown).toHaveBeenLastCalledWith("Armour", { mode: "combat" });
  });

  it("opens the breakdown of a sidebar stat in Effective DPS", async () => {
    const build = await evaluatedBuild(POE1_XML);
    const getStatBreakdown = vi.fn<GetBreakdown>(noBreakdown);
    const { rerender } = render(tab({ build, getStatBreakdown, selectedStat: "Armour" }));
    selectMode("unbuffed");
    rerender(tab({ build, getStatBreakdown, selectedStat: "Armour", sidebarClicks: 1 }));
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

async function twoGroupDemoBuild(): Promise<BuildView> {
  const base = await evaluatedBuild(POE1_XML);
  const [first] = base.skills;
  if (first === undefined) {
    throw new Error("missing demo skill");
  }
  return {
    ...base,
    skills: [first, { ...first, display_label: "Other", label: "Other" }],
  };
}

describe("calcs tab minion option", () => {
  it("keeps the focus while the tab loads the minion without rendering status text", async () => {
    const pending = createDeferred<CalcsInspectView>();
    const inspectCalcs = vi
      .fn<Inspect>()
      .mockResolvedValueOnce(await minionView(true))
      .mockImplementationOnce(async () => pending.promise);
    const option = await minionTab(inspectCalcs);
    option.focus();
    fireEvent.click(option);
    expect(screen.queryByRole("status")).toBeNull();
    expect(optionHasFocus()).toBe(true);

    pending.resolve(await minionView(true));
    await vi.waitFor(() => {
      expect(inspectCalcs).toHaveBeenCalledTimes(2);
    });
    expect(optionHasFocus()).toBe(true);
  });

  it("goes away with a skill that has no minion", async () => {
    const twoGroups = await twoGroupDemoBuild();
    const inspectCalcs = vi
      .fn<Inspect>()
      .mockResolvedValueOnce(await minionView(true))
      .mockResolvedValueOnce(await minionView(false));
    render(
      <CalcsTabHarness
        build={twoGroups}
        buildRevision={1}
        getStatBreakdown={noBreakdown}
        inspectCalcs={inspectCalcs}
      />,
    );
    await screen.findByLabelText(MINION);
    fireEvent.change(screen.getByLabelText("Socket Group"), { target: { value: "1" } });
    await vi.waitFor(() => {
      expect(screen.queryByLabelText(MINION)).toBeNull();
    });
  });
});
