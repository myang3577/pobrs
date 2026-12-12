// @vitest-environment jsdom

// Tree nodes outside an ascendancy have a null ascendancy name, as the IPC payload has.
/* oxlint-disable unicorn/no-null */

// Node IDs, deltas, and generations read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  NodePowerRequest,
  NodePowerResult,
  TreeGraphView,
  TreeNodeView,
} from "../../../backend/types";
import { act, renderHook } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { usePowerWithReport } from "./use-power-report";

const NODE: TreeNodeView = {
  ascendancy: false,
  ascendancy_name: null,
  granted_skills: [],
  id: 7,
  kind: "notable",
  mastery_effects: [],
  name: "Candidate",
  stats: [],
  unsupported_lines: [],
  x: 0,
  y: 0,
};
const TREE: TreeGraphView = { edges: [], nodes: [NODE], version: "test" };
const RESULT: NodePowerResult = {
  clusters: [],
  entries: [
    {
      allocated: false,
      defence: null,
      mastery_effect: null,
      node_id: 7,
      per_point: 10,
      per_point_text: "10",
      points: 2,
      power: 20,
      power_text: "20",
    },
  ],
  lower_is_better: false,
  request: { max_depth: null, metric: { kind: "stat", stat: "Life" }, weapon_set: 0 },
};

interface Props {
  readonly allocated: ReadonlySet<number>;
  readonly buildGeneration: number;
  readonly revision: string;
  readonly path: readonly number[];
}

const INITIAL: Props = { allocated: new Set(), buildGeneration: 1, path: [6, 7], revision: "a" };

/** Renders the hook with the life heatmap on and the drawer open. */
async function renderOpenReport(
  nextResult: NodePowerResult = RESULT,
): Promise<ReturnType<typeof renderHook<ReturnType<typeof usePowerWithReport>, Props>>> {
  const compute = vi
    .fn<(request: NodePowerRequest) => Promise<NodePowerResult>>()
    .mockResolvedValueOnce(RESULT)
    .mockResolvedValue(nextResult);
  const onCenter = vi.fn<(node: { readonly x: number; readonly y: number }) => void>();
  const hook = renderHook(
    ({ allocated, buildGeneration, path, revision }: Props) =>
      usePowerWithReport(
        { allocMode: 0, compute, enabled: true, game: "poe1", revision },
        { allocated, buildGeneration, onCenter, pathTo: () => path, tree: TREE },
      ),
    { initialProps: INITIAL },
  );
  await act(async () => {
    hook.result.current.power.control?.onMetric({ kind: "stat", stat: "Life" });
    hook.result.current.power.setReportOpen(true);
    await Promise.resolve();
  });
  await vi.waitFor(() => {
    expect(hook.result.current.power.result).toBe(RESULT);
  });
  return hook;
}

/** Hovers and focuses the row of `NODE`. */
function hoverAndFocus(hook: Awaited<ReturnType<typeof renderOpenReport>>): void {
  act(() => {
    hook.result.current.report.panel?.onHover(NODE.id);
    hook.result.current.report.panel?.onSelect(NODE);
  });
}

function selection(hook: Awaited<ReturnType<typeof renderOpenReport>>): unknown[] {
  const { report } = hook.result.current;
  return [report.focusedId, report.previewPath];
}

describe(usePowerWithReport, () => {
  it("previews and focuses a hovered and selected row", async () => {
    const hook = await renderOpenReport();
    hoverAndFocus(hook);
    expect(selection(hook)).toStrictEqual([7, [6, 7]]);
    expect(hook.result.current.report.panel).toMatchObject({ error: "", loading: false });
  });

  it("drops the hovered row and the focus when the drawer closes or the stat changes", async () => {
    const hook = await renderOpenReport();
    hoverAndFocus(hook);
    act(() => {
      hook.result.current.power.setReportOpen(false);
    });
    expect(selection(hook)).toStrictEqual([undefined, undefined]);

    act(() => {
      hook.result.current.power.setReportOpen(true);
    });
    hoverAndFocus(hook);
    act(() => {
      hook.result.current.power.control?.onMetric({ kind: "stat", stat: "Mana" });
    });
    expect(selection(hook)).toStrictEqual([undefined, undefined]);
  });

  it("drops the hovered row and the focus when another build loads", async () => {
    const hook = await renderOpenReport();
    hoverAndFocus(hook);
    hook.rerender({ ...INITIAL, buildGeneration: 2 });
    expect(selection(hook)).toStrictEqual([undefined, undefined]);
  });

  it("does not resurrect the hovered preview path after a revision recomputes", async () => {
    const recomputed: NodePowerResult = { ...RESULT };
    const hook = await renderOpenReport(recomputed);
    hoverAndFocus(hook);
    expect(selection(hook)).toStrictEqual([7, [6, 7]]);

    hook.rerender({ ...INITIAL, revision: "b" });
    expect(selection(hook)).toStrictEqual([7, undefined]);

    await vi.waitFor(() => {
      expect(hook.result.current.power.result).toBe(recomputed);
    });
    expect(selection(hook)).toStrictEqual([7, undefined]);
  });

  it("clears the focus on allocation so undoing does not restore it", async () => {
    const hook = await renderOpenReport();
    hoverAndFocus(hook);
    hook.rerender({ ...INITIAL, allocated: new Set([7]) });
    expect(hook.result.current.report.focusedId).toBeUndefined();

    hook.rerender({ ...INITIAL, allocated: new Set() });
    expect(hook.result.current.report.focusedId).toBeUndefined();
  });

  it("focuses an allocated row until an edit removes its node", async () => {
    const hook = await renderOpenReport();
    hook.rerender({ ...INITIAL, allocated: new Set([NODE.id]) });
    hoverAndFocus(hook);
    expect(hook.result.current.report.focusedId).toBe(NODE.id);

    hook.rerender({ ...INITIAL, allocated: new Set() });
    expect(hook.result.current.report.focusedId).toBeUndefined();
  });

  it("keeps the canvas preview when the row path is empty", async () => {
    const hook = await renderOpenReport();
    hook.rerender({ ...INITIAL, path: [] });
    hoverAndFocus(hook);
    expect(selection(hook)).toStrictEqual([7, undefined]);
  });
});
