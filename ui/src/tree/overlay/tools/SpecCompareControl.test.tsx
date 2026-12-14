// Spec IDs and node IDs read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

// Props and mock functions are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { TreeSpecDiff, TreeSpecSummary } from "../../../backend/types";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { CompareTreeSpecsFn } from "./use-spec-compare";
import type { JSX } from "react";
import { SpecCompareControl } from "./SpecCompareControl";
import { createDeferred } from "../../../testing/test-support";
import { createElement } from "react";
import { useSpecCompare } from "./use-spec-compare";

const DIFF: TreeSpecDiff = {
  added_masteries: [],
  added_nodes: [5, 6],
  ascendancy_changed: false,
  changed_jewels: [],
  changed_masteries: [],
  changed_overrides: [],
  class_changed: false,
  removed_masteries: [],
  removed_nodes: [2, 3, 4],
  shared_node_count: 1,
  weapon_set_diffs: [],
};

function spec(id: number, title: string, olderVersion: string | null = null): TreeSpecSummary {
  return { id, older_version: olderVersion, title };
}

const TWO_SPECS = [spec(1, "Endgame"), spec(2, "Leveling", "3.29")];
const THREE_SPECS = [spec(1, "A"), spec(2, "B"), spec(3, "C")];
/** `THREE_SPECS` after deleting C. */
const AFTER_DELETING_LAST = [spec(1, "A"), spec(2, "B")];

interface HarnessProps {
  readonly activeSpec: number;
  readonly sets: readonly TreeSpecSummary[];
  readonly compareTreeSpecs: CompareTreeSpecsFn;
  readonly buildGeneration?: number | undefined;
  readonly buildRevision?: number | undefined;
  readonly onManageSpecs?: (() => void) | undefined;
}

function Harness(props: HarnessProps): JSX.Element {
  const state = useSpecCompare({
    activeSpec: props.activeSpec,
    buildGeneration: props.buildGeneration ?? 1,
    buildRevision: props.buildRevision ?? 1,
    compareTreeSpecs: props.compareTreeSpecs,
    sets: props.sets,
  });
  let overlayLabel = "none";
  if (state.overlay !== undefined) {
    overlayLabel = `${state.overlay.addedNodes.size}/${state.overlay.removedNodes.size}/${state.overlay.movedNodes.size}`;
  }
  return (
    <div>
      <SpecCompareControl sets={props.sets} state={state} onManageSpecs={props.onManageSpecs} />
      <output aria-label="Overlay state">{overlayLabel}</output>
    </div>
  );
}

function overlayState(): string | null {
  return screen.getByLabelText("Overlay state").textContent;
}

function compareCheck(): HTMLElement {
  return screen.getByLabelText("Compare:");
}

function compareSelect(): HTMLSelectElement {
  return screen.getByLabelText<HTMLSelectElement>("Compared tree");
}

type Rerender = (next: Partial<HarnessProps>) => void;

/** Renders the compare with the two specs and the first spec active, and returns a rerender. */
function renderCompare(
  compareTreeSpecs: CompareTreeSpecsFn,
  props?: Partial<HarnessProps>,
): Rerender {
  const initial: HarnessProps = { activeSpec: 1, compareTreeSpecs, sets: TWO_SPECS, ...props };
  const view = render(createElement(Harness, initial));
  return (next) => {
    view.rerender(createElement(Harness, { ...initial, ...next }));
  };
}

/** Checks Compare, picks the spec, and waits for the overlay. */
async function compareWith(specId: string, overlay: string): Promise<void> {
  fireEvent.click(compareCheck());
  fireEvent.change(compareSelect(), { target: { value: specId } });
  await vi.waitFor(() => {
    expect(overlayState()).toBe(overlay);
  });
}

function resolvedCompare(diff: TreeSpecDiff = DIFF): ReturnType<typeof vi.fn<CompareTreeSpecsFn>> {
  return vi.fn<CompareTreeSpecsFn>().mockResolvedValue(diff);
}

describe(SpecCompareControl, () => {
  it("lists all specs and the manager while Compare is checked", () => {
    const compare = resolvedCompare();
    renderCompare(compare, { onManageSpecs: vi.fn<() => void>() });
    expect(screen.queryByLabelText("Compared tree")).toBeNull();

    fireEvent.click(compareCheck());
    expect([...compareSelect().options].map((option) => option.text)).toStrictEqual([
      "Endgame",
      "[3.29] Leveling",
      "Manage trees... (ctrl-m)",
    ]);
    // The first spec is the compared spec, so the active first spec shows no difference.
    expect([compareSelect().value, compare.mock.calls]).toStrictEqual(["1", []]);

    fireEvent.click(compareCheck());
    expect(screen.queryByLabelText("Compared tree")).toBeNull();
  });

  it("opens the spec manager from the last entry", () => {
    const onManageSpecs = vi.fn<() => void>();
    renderCompare(resolvedCompare(), { onManageSpecs });
    fireEvent.click(compareCheck());
    fireEvent.change(compareSelect(), { target: { value: "manage" } });
    expect(onManageSpecs).toHaveBeenCalledExactlyOnceWith();
    expect(compareSelect().value).toBe("1");
  });

  it("draws the diff of the compared spec while Compare is checked", async () => {
    const compare = resolvedCompare();
    const rerender = renderCompare(compare);
    await compareWith("2", "2/3/0");
    expect(compare).toHaveBeenCalledWith(1, 2);

    // The compared spec stays when the active spec changes, as upstream keeps it.
    rerender({ activeSpec: 2 });
    expect([overlayState(), compareSelect().value]).toStrictEqual(["none", "2"]);

    fireEvent.click(compareCheck());
    rerender({ activeSpec: 1 });
    expect(overlayState()).toBe("none");
  });

  it("compares the last spec when the compared spec is deleted", async () => {
    const compare = resolvedCompare();
    const rerender = renderCompare(compare, { sets: THREE_SPECS });
    await compareWith("3", "2/3/0");

    rerender({ buildRevision: 2, sets: AFTER_DELETING_LAST });
    expect(compareSelect().value).toBe("2");
    await vi.waitFor(() => {
      expect(compare).toHaveBeenLastCalledWith(1, 2);
    });
  });

  it("starts unchecked for another build", () => {
    const rerender = renderCompare(resolvedCompare());
    fireEvent.click(compareCheck());
    rerender({ buildGeneration: 2 });
    expect(screen.queryByLabelText("Compared tree")).toBeNull();
  });

  it("keeps the overlay of the same spec pair while a build edit refetches it", async () => {
    const refetch = createDeferred<TreeSpecDiff>();
    const compare = resolvedCompare();
    compare.mockResolvedValueOnce(DIFF).mockReturnValueOnce(refetch.promise);
    const rerender = renderCompare(compare);
    await compareWith("2", "2/3/0");

    rerender({ buildRevision: 2 });
    expect([compare.mock.calls.length, overlayState()]).toStrictEqual([2, "2/3/0"]);

    await act(async () => {
      refetch.resolve({ ...DIFF, added_nodes: [5] });
      await Promise.resolve();
    });
    expect(overlayState()).toBe("1/3/0");
  });

  it("draws the nodes that move between weapon sets", async () => {
    renderCompare(
      resolvedCompare({
        ...DIFF,
        weapon_set_diffs: [
          { added_nodes: [], removed_nodes: [], set_number: 1 },
          // Node 5 is new and node 2 is gone, so only 7, 8, and 9 move between sets.
          { added_nodes: [5, 8, 9], removed_nodes: [2, 7], set_number: 2 },
        ],
      }),
    );
    await compareWith("2", "2/3/3");
    expect(overlayState()).toBe("2/3/3");
  });
});
