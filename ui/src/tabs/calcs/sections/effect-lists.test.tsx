import type { CalcsInspectView, CalcsSkillTarget } from "../../../backend/types";
import {
  CalcsTabHarness,
  POE1_XML,
  evaluatedBuild,
  stubInspection,
} from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";

type Inspect = (target: CalcsSkillTarget, cell?: string) => Promise<CalcsInspectView>;

const STRINGS = {
  BuffList: "Hatred, Precision",
  CombatList: "4 Power Charges, Onslaught",
  CurseList: "Sniper's Mark",
  "Minion.BuffList": "Hatred",
  "Minion.CombatList": "3 Power Charges",
  "Minion.CurseList": "Sniper's Mark",
};

const TOTAL_DPS = 1;

async function noBreakdown(): Promise<undefined> {
  await Promise.resolve();
}

/** The labels and texts of the lists. */
function rows(): string[] {
  return within(screen.getByLabelText("Effects"))
    .getAllByRole("term")
    .map((term) => `${term.textContent ?? ""} ${term.nextElementSibling?.textContent ?? ""}`);
}

async function view(hasMinion: boolean): Promise<CalcsInspectView> {
  const inspection = stubInspection(await evaluatedBuild(POE1_XML), TOTAL_DPS);
  return { ...inspection, has_minion: hasMinion, strings: STRINGS };
}

async function renderTab(hasMinion: boolean): Promise<ReturnType<typeof vi.fn<Inspect>>> {
  const inspectCalcs = vi.fn<Inspect>(async () => view(hasMinion));
  render(
    <CalcsTabHarness
      build={await evaluatedBuild(POE1_XML)}
      buildRevision={1}
      getStatBreakdown={noBreakdown}
      inspectCalcs={inspectCalcs}
    />,
  );
  await vi.waitFor(() => {
    expect(rows()).toContain("Aura and Buff Skills: Hatred, Precision");
  });
  return inspectCalcs;
}

function selectMode(value: string): void {
  fireEvent.change(screen.getByLabelText("Calculation mode"), { target: { value } });
}

describe("calcs tab effect lists", () => {
  it("shows the lists that the mode includes", async () => {
    await renderTab(false);
    expect(rows()).toStrictEqual([
      "Aura and Buff Skills: Hatred, Precision",
      "Combat Buffs: 4 Power Charges, Onslaught",
      "Curses and Debuffs: Sniper's Mark",
    ]);
    selectMode("combat");
    await vi.waitFor(() => {
      expect(rows()).toStrictEqual([
        "Aura and Buff Skills: Hatred, Precision",
        "Combat Buffs: 4 Power Charges, Onslaught",
      ]);
    });
    selectMode("unbuffed");
    await vi.waitFor(() => {
      expect(within(screen.getByLabelText("Effects")).queryAllByRole("term")).toStrictEqual([]);
    });
  });

  it("shows the lists of the minion", async () => {
    await renderTab(true);
    fireEvent.click(await screen.findByLabelText("Show minion stats"));
    await vi.waitFor(() => {
      expect(rows()).toStrictEqual([
        "Aura and Buff Skills: Hatred",
        "Combat Buffs: 3 Power Charges",
        "Curses and Debuffs: Sniper's Mark",
      ]);
    });
  });

  it("opens the modifiers of the buffs and of the curses", async () => {
    const inspectCalcs = await renderTab(false);
    fireEvent.click(screen.getByLabelText("Aura and Buff Skills: Hatred, Precision"));
    await vi.waitFor(() => {
      expect(inspectCalcs).toHaveBeenLastCalledWith(expect.anything(), "SkillBuffs");
    });
    fireEvent.click(screen.getByLabelText("Curses and Debuffs: Sniper's Mark"));
    await vi.waitFor(() => {
      expect(inspectCalcs).toHaveBeenLastCalledWith(expect.anything(), "SkillDebuffs");
    });
    expect(screen.queryByLabelText(/^Combat Buffs/u)).toBeNull();
  });
});
