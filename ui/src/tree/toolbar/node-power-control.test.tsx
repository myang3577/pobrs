// Test bodies read as one sequence of user steps.

// Node IDs, deltas, and weapon sets read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Each test renders once, so inline prop objects cost nothing.
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

import type { AllocMode, NodePowerResult, PowerStat } from "../../backend/types";
import { act, fireEvent, render, renderHook, screen, within } from "@testing-library/react";
import { createDeferred, openTab, renderLoadedPoe1 } from "../../testing/test-support";
import { demoBuild, demoTree } from "../../backend/mock-demo";
import { describe, expect, it, vi } from "vitest";
import { NodePowerControl } from "./NodePowerControl";
import { mockNodePower } from "../../backend/mock-edits";
import { useNodePower } from "./use-node-power";

type Compute = (stat: PowerStat, weaponSet: AllocMode) => Promise<NodePowerResult>;

interface HookProps {
  readonly revision: string;
  readonly allocMode: AllocMode;
}

interface PowerHook {
  readonly current: ReturnType<typeof useNodePower>;
}
type Pending = readonly [ReturnType<typeof createDeferred<NodePowerResult>>, NodePowerResult];

/** Resolves the stale request, then the current one. Returns the hook state between them. */
async function resolveStaleThenCurrent(
  power: PowerHook,
  stale: Pending,
  current: Pending,
): Promise<readonly [boolean, number]> {
  await act(async () => {
    stale[0].resolve(stale[1]);
    await stale[0].promise;
  });
  const between = [power.current.loading, power.current.colors.size] as const;
  await act(async () => {
    current[0].resolve(current[1]);
    await current[0].promise;
  });
  return between;
}

/** Checks that the stale response changed nothing and only the current one colors nodes. */
function expectOnlyCurrentApplied(power: PowerHook, staleState: readonly [boolean, number]): void {
  expect(staleState).toStrictEqual([true, 0]);
  expect(power.current.loading).toBe(false);
  expect([...power.current.colors.keys()]).toStrictEqual([9]);
}

function result(nodeId: number, delta: number): NodePowerResult {
  return {
    entries: [{ delta, node_id: nodeId, points: 1 }],
    max_abs_delta: Math.abs(delta),
    stat: "life",
  };
}

describe("node power selector", () => {
  it("selects Off, DPS, Life, ES, and EHP", () => {
    const onStat = vi.fn<(stat: PowerStat | undefined) => void>();
    render(<NodePowerControl power={{ error: "", loading: false, onStat, stat: undefined }} />);
    const select = screen.getByLabelText<HTMLSelectElement>("Power");

    fireEvent.change(select, { target: { value: "ehp" } });
    fireEvent.change(select, { target: { value: "off" } });

    expect([...select.options].map((option) => option.text)).toStrictEqual([
      "Off",
      "DPS",
      "Life",
      "ES",
      "EHP",
    ]);
    expect(onStat.mock.calls).toStrictEqual([["ehp"], [undefined]]);
    expect(screen.queryByRole("list", { name: "Power legend" })).toBeNull();
  });

  it("labels the legend and shows the request state", () => {
    const onStat = vi.fn<(stat: PowerStat | undefined) => void>();
    render(<NodePowerControl power={{ error: "no data", loading: true, onStat, stat: "life" }} />);
    const legend = screen.getByRole("list", { name: "Power legend" });

    expect(
      within(legend)
        .getAllByRole("listitem")
        .map((item) => item.textContent),
    ).toStrictEqual(["Negative", "Zero", "Positive"]);
    expect(screen.getByRole("status").textContent).toBe("Calculating power…");
    expect(screen.getByRole("alert").textContent).toBe("Power failed: no data");
  });
});

describe("node power requests", () => {
  it("drops stale responses when the revision or allocation mode changes", async () => {
    const first = createDeferred<NodePowerResult>();
    const second = createDeferred<NodePowerResult>();
    const compute = vi
      .fn<Compute>()
      .mockReturnValueOnce(first.promise)
      .mockReturnValueOnce(second.promise);
    const initialProps: HookProps = { allocMode: 0, revision: "r1" };
    const { result: power, rerender } = renderHook(
      ({ revision, allocMode }: HookProps) =>
        useNodePower({ allocMode, compute, enabled: true, revision }),
      { initialProps },
    );
    act(() => {
      power.current.setStat("life");
    });
    rerender({ allocMode: 1, revision: "r2" });
    const staleState = await resolveStaleThenCurrent(
      power,
      [first, result(7, 5)],
      [second, result(9, -2)],
    );

    expect(compute.mock.calls).toStrictEqual([
      ["life", 0],
      ["life", 1],
    ]);
    expectOnlyCurrentApplied(power, staleState);
  });

  it("drops a pending response when the stat changes", async () => {
    const dps = createDeferred<NodePowerResult>();
    const life = createDeferred<NodePowerResult>();
    const compute = vi
      .fn<Compute>()
      .mockReturnValueOnce(dps.promise)
      .mockReturnValueOnce(life.promise);
    const { result: power } = renderHook(() =>
      useNodePower({ allocMode: 0, compute, enabled: true, revision: "r1" }),
    );
    act(() => {
      power.current.setStat("dps");
    });
    act(() => {
      power.current.setStat("life");
    });
    const staleState = await resolveStaleThenCurrent(
      power,
      [dps, { ...result(7, 5), stat: "dps" }],
      [life, result(9, -2)],
    );

    expect(compute.mock.calls).toStrictEqual([
      ["dps", 0],
      ["life", 0],
    ]);
    expectOnlyCurrentApplied(power, staleState);
  });

  it("reports a failure, clears it when turned off, and hides without a build", async () => {
    const compute = vi.fn<Compute>().mockRejectedValue(new Error("game data is not loaded"));
    const { result: power } = renderHook(() =>
      useNodePower({ allocMode: 0, compute, enabled: true, revision: "r1" }),
    );
    await act(async () => {
      power.current.setStat("dps");
      await Promise.resolve();
    });
    const failed = power.current.error;
    act(() => {
      power.current.setStat(undefined);
    });
    const hidden = renderHook(() =>
      useNodePower({ allocMode: 0, compute, enabled: false, revision: "r1" }),
    );

    expect(failed).toBe("game data is not loaded");
    expect([power.current.error, power.current.loading]).toStrictEqual(["", false]);
    expect(hidden.result.current.control).toBeUndefined();
  });
});

describe("tree power heatmap in the app", () => {
  it("calculates the heatmap of the selected stat for the active build", async () => {
    const client = await renderLoadedPoe1();
    const compute = vi.spyOn(client, "computeNodePower");
    openTab("Tree");

    fireEvent.change(await screen.findByLabelText("Power"), { target: { value: "life" } });

    await vi.waitFor(() => {
      expect(screen.queryByText("Calculating power…")).toBeNull();
    });
    expect(compute.mock.calls).toStrictEqual([["life", 0]]);
    expect(screen.getByRole("list", { name: "Power legend" })).toBeInstanceOf(HTMLElement);
    expect(screen.queryByText(/Power failed/u)).toBeNull();
  });

  it("evaluates the nearest candidates with their full path in the mock backend", async () => {
    const client = await renderLoadedPoe1();

    // Nodes 1 to 4 are allocated. Keystone 6 is two points away; node 8 is a socket.
    await expect(client.computeNodePower("life", 0)).resolves.toStrictEqual({
      entries: [{ delta: 20, node_id: 6, points: 2 }],
      max_abs_delta: 20,
      stat: "life",
    });
  });

  it("rejects a weapon set on PoE 1 in the mock backend even without candidates", () => {
    const tree = demoTree("poe1");
    const context = { evaluate: () => ({}), tree, weaponSet: 1 } as const;
    // Without a finite baseline stat there are no candidates to evaluate.
    const build = { ...demoBuild("poe1", true), stats: {} };
    expect(mockNodePower(build, "life", { ...context, weaponSet: 0 })).toStrictEqual({
      entries: [],
      max_abs_delta: 0,
      stat: "life",
    });
    expect(() => mockNodePower(build, "life", context)).toThrow(
      "weapon set passive allocation is only supported for PoE 2",
    );
  });
});
