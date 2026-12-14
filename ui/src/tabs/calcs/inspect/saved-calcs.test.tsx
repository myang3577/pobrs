import type {
  BuildView,
  CalcsInspectView,
  CalcsSkillTarget,
  IpcClient,
  ViewStateChange,
} from "../../../backend/types";
import {
  CalcsTabHarness,
  POE1_XML,
  evaluatedBuild,
  stubInspection,
} from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { createElement } from "react";

type SetViewState = (change: ViewStateChange) => void;

const FIRST_REVISION = 0;
const MAIN_GROUP = 1;

/** Renders the Calcs tab of `build` and returns the function that keeps its view state. */
function renderSavedCalcs(build: BuildView): ReturnType<typeof vi.fn<SetViewState>> {
  const onSetViewState = vi.fn<SetViewState>();
  const inspect = vi
    .fn<(target: CalcsSkillTarget, cell?: string) => Promise<CalcsInspectView>>()
    .mockResolvedValue(stubInspection(build, MAIN_GROUP));
  const breakdown = vi.fn<IpcClient["getStatBreakdown"]>();
  render(
    createElement(CalcsTabHarness, {
      build,
      buildRevision: FIRST_REVISION,
      getStatBreakdown: breakdown,
      inspectCalcs: inspect,
      onSetViewState,
    }),
  );
  return onSetViewState;
}

/** A demo build whose saved Calcs tab shows the main group in combat. */
async function combatBuild(): Promise<BuildView> {
  const evaluated = await evaluatedBuild(POE1_XML);
  const calcs = { buff_mode: "combat", show_minion: false, skill_number: MAIN_GROUP } as const;
  return { ...evaluated, view_state: { ...evaluated.view_state, calcs } };
}

describe("the saved state of the Calcs tab", () => {
  it("opens with the saved mode of the build and keeps a new mode in the build", async () => {
    const onSetViewState = renderSavedCalcs(await combatBuild());
    const mode = screen.getByLabelText<HTMLSelectElement>("Calculation Mode");
    expect(mode.value).toBe("combat");
    expect(onSetViewState).not.toHaveBeenCalled();
    fireEvent.change(mode, { target: { value: "buffed" } });
    await vi.waitFor(() => {
      expect(onSetViewState).toHaveBeenLastCalledWith({
        buff_mode: "buffed",
        kind: "calcs_skill",
        show_minion: false,
        skill_number: MAIN_GROUP,
      });
    });
  });

  it("keeps the collapsed state of a sub-section and View Skill Details", async () => {
    const onSetViewState = renderSavedCalcs(await combatBuild());
    const toggle = await screen.findByRole("button", { name: "Collapse Skill Hit Damage" });
    fireEvent.click(toggle);
    const detailsToggle = screen.getByRole("button", { name: "Collapse View Skill Details" });
    fireEvent.click(detailsToggle);
    expect(onSetViewState.mock.calls).toStrictEqual([
      [{ collapsed: true, id: "HitDamage", kind: "calcs_section", subsection: "SkillHitDamage" }],
      [
        {
          collapsed: true,
          id: "SkillSelect",
          kind: "calcs_section",
          subsection: "ViewSkillDetails",
        },
      ],
    ]);
  });
});
