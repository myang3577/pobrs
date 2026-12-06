// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/no-magic-numbers */

import type { NamedSetSummary, TreeSpecDiff } from "../../../backend/types";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import type { CompareTreeSpecsFn } from "./use-spec-compare";
import type { JSX } from "react";
import { SpecCompareControl } from "./SpecCompareControl";
import { useSpecCompare } from "./use-spec-compare";

const DIFF: TreeSpecDiff = {
  added_masteries: [],
  added_nodes: [5, 6],
  ascendancy_changed: false,
  changed_masteries: [],
  class_changed: false,
  removed_masteries: [],
  removed_nodes: [2, 3, 4],
  shared_node_count: 1,
  weapon_set_diffs: [],
};

const ONE_SPEC: readonly NamedSetSummary[] = [{ id: 1, title: "Default" }];
const ONLY_SECOND_SPEC: readonly NamedSetSummary[] = [{ id: 2, title: "Leveling" }];
const TWO_SPECS: readonly NamedSetSummary[] = [
  { id: 1, title: "Endgame" },
  { id: 2, title: "Leveling" },
];

function Harness({
  activeSpec,
  sets,
  compareTreeSpecs,
}: {
  readonly activeSpec: number;
  readonly sets: readonly NamedSetSummary[];
  readonly compareTreeSpecs: CompareTreeSpecsFn;
}): JSX.Element {
  const state = useSpecCompare({
    activeSpec,
    buildGeneration: 1,
    buildRevision: 1,
    compareTreeSpecs,
    sets,
  });
  let overlayLabel = "none";
  if (state.overlay !== undefined) {
    overlayLabel = `${state.overlay.addedNodes.size}/${state.overlay.removedNodes.size}`;
  }
  return (
    <div>
      <SpecCompareControl activeSpec={activeSpec} sets={sets} state={state} />
      <output aria-label="Overlay state">{overlayLabel}</output>
    </div>
  );
}

describe(SpecCompareControl, () => {
  it("hides the selector when fewer than two specs exist", () => {
    const compare = vi.fn<CompareTreeSpecsFn>().mockResolvedValue(DIFF);
    render(<Harness activeSpec={1} sets={ONE_SPEC} compareTreeSpecs={compare} />);
    expect(screen.queryByLabelText("Compare spec")).toBeNull();
  });

  it("loads spec diff, shows +N / -M legend, and clears on active spec switch", async () => {
    const compare = vi.fn<CompareTreeSpecsFn>().mockResolvedValue(DIFF);
    const { rerender } = render(
      <Harness activeSpec={1} sets={TWO_SPECS} compareTreeSpecs={compare} />,
    );

    fireEvent.change(screen.getByLabelText("Compare spec"), { target: { value: "2" } });

    const summary = await screen.findByLabelText("Spec compare summary");
    expect(summary.textContent).toBe("+2 / -3 nodes");
    expect(compare).toHaveBeenCalledWith(1, 2);
    expect(screen.getByLabelText("Overlay state").textContent).toBe("2/3");

    rerender(<Harness activeSpec={2} sets={TWO_SPECS} compareTreeSpecs={compare} />);
    expect(screen.queryByLabelText("Spec compare summary")).toBeNull();
    expect(screen.getByLabelText("Overlay state").textContent).toBe("none");
  });

  it("clears comparison cleanly when the compared spec is deleted", async () => {
    const compare = vi.fn<CompareTreeSpecsFn>().mockResolvedValue(DIFF);
    const { rerender } = render(
      <Harness activeSpec={2} sets={TWO_SPECS} compareTreeSpecs={compare} />,
    );

    fireEvent.change(screen.getByLabelText("Compare spec"), { target: { value: "1" } });
    const summary = await screen.findByLabelText("Spec compare summary");
    expect(summary.textContent).toBe("+2 / -3 nodes");

    rerender(<Harness activeSpec={2} sets={ONLY_SECOND_SPEC} compareTreeSpecs={compare} />);
    expect(screen.queryByLabelText("Compare spec")).toBeNull();
    expect(screen.getByLabelText("Overlay state").textContent).toBe("none");
  });
});
