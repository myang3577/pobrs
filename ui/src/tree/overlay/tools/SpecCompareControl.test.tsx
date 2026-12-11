// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/no-magic-numbers */

// Tree node fixtures mirror Rust Option null payloads.
/* oxlint-disable unicorn/no-null */

import type { NamedSetSummary, TreeGraphView, TreeSpecDiff } from "../../../backend/types";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { CompareTreeSpecsFn } from "./use-spec-compare";
import type { JSX } from "react";
import { SpecCompareControl } from "./SpecCompareControl";
import { createDeferred } from "../../../testing/test-support";
import { useSpecCompare } from "./use-spec-compare";

const DIFF: TreeSpecDiff = {
  added_masteries: [],
  added_nodes: [5, 6],
  ascendancy_changed: false,
  changed_masteries: [],
  changed_overrides: [],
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

const THREE_SPECS: readonly NamedSetSummary[] = [
  { id: 1, title: "A" },
  { id: 2, title: "B" },
  { id: 3, title: "C" },
];
/** `THREE_SPECS` after deleting A. The IDs are positions, so C now has ID 2. */
const AFTER_DELETING_FIRST: readonly NamedSetSummary[] = [
  { id: 1, title: "B" },
  { id: 2, title: "C" },
];

function treeWith(ids: readonly number[]): TreeGraphView {
  return {
    edges: [],
    nodes: ids.map((id) => ({
      ascendancy: false,
      ascendancy_name: null,
      id,
      kind: "normal",
      mastery_effects: [],
      name: `Node ${id}`,
      stats: [],
      x: 0,
      y: 0,
    })),
    version: "3_30",
  };
}

function Harness({
  activeSpec,
  sets,
  compareTreeSpecs,
  buildRevision = 1,
  tree,
}: {
  readonly activeSpec: number;
  readonly sets: readonly NamedSetSummary[];
  readonly compareTreeSpecs: CompareTreeSpecsFn;
  readonly buildRevision?: number;
  readonly tree?: TreeGraphView;
}): JSX.Element {
  const state = useSpecCompare({
    activeSpec,
    buildGeneration: 1,
    buildRevision,
    compareTreeSpecs,
    sets,
    tree,
  });
  let overlayLabel = "none";
  if (state.overlay !== undefined) {
    overlayLabel = `${state.overlay.addedNodes.size}/${state.overlay.removedNodes.size}/${state.overlay.movedNodes.size}`;
  }
  return (
    <div>
      <SpecCompareControl activeSpec={activeSpec} sets={sets} state={state} />
      <output aria-label="Overlay state">{overlayLabel}</output>
    </div>
  );
}

/** Tree that draws every node of `DIFF` except added node 6. */
const TREE_WITHOUT_NODE_6 = treeWith([2, 3, 4, 5]);

async function compareFirstWithSecond(
  compare: CompareTreeSpecsFn,
): Promise<ReturnType<typeof render>> {
  const view = render(<Harness activeSpec={1} sets={TWO_SPECS} compareTreeSpecs={compare} />);
  fireEvent.change(screen.getByLabelText("Compare spec"), { target: { value: "2" } });
  await screen.findByLabelText("Spec compare summary");
  return view;
}

describe(SpecCompareControl, () => {
  it("hides the selector when fewer than two specs exist", () => {
    const compare = vi.fn<CompareTreeSpecsFn>().mockResolvedValue(DIFF);
    render(<Harness activeSpec={1} sets={ONE_SPEC} compareTreeSpecs={compare} />);
    expect(screen.queryByLabelText("Compare spec")).toBeNull();
  });

  it("loads spec diff, shows +N / -M legend, and clears on active spec switch", async () => {
    const compare = vi.fn<CompareTreeSpecsFn>().mockResolvedValue(DIFF);
    const { rerender } = await compareFirstWithSecond(compare);

    expect(screen.getByLabelText("Spec compare summary").textContent).toBe("+2 / -3 nodes");
    expect(compare).toHaveBeenCalledWith(1, 2);
    expect(screen.getByLabelText("Overlay state").textContent).toBe("2/3/0");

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

  it("clears comparison when deleting the active spec gives other specs new IDs", async () => {
    const compare = vi.fn<CompareTreeSpecsFn>().mockResolvedValue(DIFF);
    const { rerender } = render(
      <Harness activeSpec={1} sets={THREE_SPECS} compareTreeSpecs={compare} />,
    );

    fireEvent.change(screen.getByLabelText("Compare spec"), { target: { value: "2" } });
    await screen.findByLabelText("Spec compare summary");
    expect(compare.mock.calls).toStrictEqual([[1, 2]]);

    rerender(<Harness activeSpec={1} sets={AFTER_DELETING_FIRST} compareTreeSpecs={compare} />);
    expect(screen.getByLabelText<HTMLSelectElement>("Compare spec").value).toBe("");
    expect(screen.queryByLabelText("Spec compare summary")).toBeNull();
    expect(screen.getByLabelText("Overlay state").textContent).toBe("none");
    expect(compare.mock.calls).toStrictEqual([[1, 2]]);
  });

  it("keeps the overlay of the same spec pair while a build edit refetches it", async () => {
    const refetch = createDeferred<TreeSpecDiff>();
    const compare = vi
      .fn<CompareTreeSpecsFn>()
      .mockResolvedValueOnce(DIFF)
      .mockReturnValueOnce(refetch.promise);
    const { rerender } = await compareFirstWithSecond(compare);

    rerender(
      <Harness activeSpec={1} sets={TWO_SPECS} compareTreeSpecs={compare} buildRevision={2} />,
    );
    expect(compare).toHaveBeenCalledTimes(2);
    expect(screen.getByText("Comparing...")).toBeDefined();
    expect(screen.getByLabelText("Overlay state").textContent).toBe("2/3/0");

    await act(async () => {
      refetch.resolve({ ...DIFF, added_nodes: [5] });
      await Promise.resolve();
    });
    expect(screen.queryByText("Comparing...")).toBeNull();
    expect(screen.getByLabelText("Overlay state").textContent).toBe("1/3/0");
  });

  it("counts added nodes missing from the active tree and lists weapon-set changes", async () => {
    const compare = vi.fn<CompareTreeSpecsFn>().mockResolvedValue({
      ...DIFF,
      weapon_set_diffs: [
        { added_nodes: [], removed_nodes: [], set_number: 1 },
        // Node 5 is new and node 2 is gone, so only 7, 8, and 9 move between sets.
        { added_nodes: [5, 8, 9], removed_nodes: [2, 7], set_number: 2 },
      ],
    });
    render(
      <Harness
        activeSpec={1}
        sets={TWO_SPECS}
        compareTreeSpecs={compare}
        tree={TREE_WITHOUT_NODE_6}
      />,
    );
    fireEvent.change(screen.getByLabelText("Compare spec"), { target: { value: "2" } });

    const summary = await screen.findByLabelText("Spec compare summary");
    expect(summary.textContent).toBe("+2 / -3 nodes (1 not on active tree)");
    expect(screen.getByLabelText("Weapon set compare summary").textContent).toBe(
      "Weapon set 2: +3 / -2",
    );
    expect(screen.getByLabelText("Overlay state").textContent).toBe("2/3/3");
  });
});
