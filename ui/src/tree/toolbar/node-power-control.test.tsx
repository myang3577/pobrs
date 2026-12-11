// Test bodies read as one sequence of user steps.

// Node IDs, deltas, and weapon sets read clearer as literals.
/* oxlint-disable eslint/max-lines, eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Each test renders once, so inline prop objects cost nothing.

import type { AllocMode, NodePowerResult, PowerStat } from "../../backend/types";
import { DUAL_POWER_COLORS, powerColor } from "../draw/node-power";
import { DUAL_POWER_SELECTION, NodePowerControl } from "./NodePowerControl";
import type { NodePowerState, PowerSelection } from "./NodePowerControl";
import { act, fireEvent, render, renderHook, screen, within } from "@testing-library/react";
import { createDeferred, openTab, renderLoadedPoe1 } from "../../testing/test-support";
import { demoBuild, demoTree } from "../../backend/mock-demo";
import { describe, expect, it, vi } from "vitest";
import type { PowerMode } from "../draw/node-power";
import { mockNodePower } from "../../backend/mock-build/passive";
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
    baseline_value: 100,
    entries: [{ delta, node_id: nodeId, points: 1 }],
    max_abs_delta: Math.abs(delta),
    stat: "life",
  };
}

/** Selector props with no-op actions, the total mode, and a closed report. */
function controlState(overrides: Partial<NodePowerState>): NodePowerState {
  return {
    error: "",
    loading: false,
    mode: "total",
    onMode: vi.fn<(mode: PowerMode) => void>(),
    onReport: vi.fn<(open: boolean) => void>(),
    onStat: vi.fn<(stat: PowerSelection | undefined) => void>(),
    reportOpen: false,
    stat: undefined,
    ...overrides,
  };
}

describe("node power selector", () => {
  it("selects Off, Offence / Defence, and each power stat", () => {
    const onStat = vi.fn<(stat: PowerSelection | undefined) => void>();
    render(<NodePowerControl power={controlState({ onStat })} />);
    const select = screen.getByLabelText<HTMLSelectElement>("Power");

    fireEvent.change(select, { target: { value: DUAL_POWER_SELECTION } });
    fireEvent.change(select, { target: { value: "ehp" } });
    fireEvent.change(select, { target: { value: "off" } });

    expect([...select.options].map((option) => option.text)).toStrictEqual([
      "Off",
      "Offence / Defence",
      "DPS",
      "Combined DPS",
      "Full DPS",
      "Life",
      "ES",
      "EHP",
      "Physical Max Hit",
      "Lightning Max Hit",
      "Cold Max Hit",
      "Fire Max Hit",
      "Chaos Max Hit",
    ]);
    expect(onStat.mock.calls).toStrictEqual([[DUAL_POWER_SELECTION], ["ehp"], [undefined]]);
    expect(screen.queryByRole("list", { name: "Power legend" })).toBeNull();
    expect(screen.queryByLabelText("Per point")).toBeNull();
  });

  it("shows the dual Offence / Defence legend when dual mode is selected", () => {
    render(<NodePowerControl power={controlState({ stat: DUAL_POWER_SELECTION })} />);
    const legend = screen.getByRole("list", { name: "Power legend" });
    expect(
      within(legend)
        .getAllByRole("listitem")
        .map((item) => item.textContent),
    ).toStrictEqual(["Offence", "Both", "Defence"]);
  });

  it("switches the per-point mode and toggles the power report", () => {
    const power = controlState({ mode: "per_point", reportOpen: true, stat: "life" });
    render(<NodePowerControl power={power} />);
    const report = screen.getByRole("button", { name: "Power Report" });

    fireEvent.click(screen.getByLabelText<HTMLInputElement>("Per point"));
    fireEvent.click(report);

    expect(power.onMode).toHaveBeenCalledWith("total");
    expect(power.onReport).toHaveBeenCalledWith(false);
    expect(report.getAttribute("aria-pressed")).toBe("true");
  });

  it("labels the legend and shows the request state", () => {
    render(
      <NodePowerControl power={controlState({ error: "no data", loading: true, stat: "life" })} />,
    );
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

  it("rescales the rings per point without a new request", async () => {
    const compute = vi.fn<Compute>().mockResolvedValue({
      baseline_value: 100,
      entries: [
        { delta: 20, node_id: 1, points: 4 },
        { delta: 10, node_id: 2, points: 1 },
      ],
      max_abs_delta: 20,
      stat: "life",
    });
    const { result: power } = renderHook(() =>
      useNodePower({ allocMode: 0, compute, enabled: true, revision: "r1" }),
    );
    await act(async () => {
      power.current.setStat("life");
      await Promise.resolve();
    });
    const total = power.current.colors;
    act(() => {
      power.current.control?.onMode("per_point");
    });

    expect(compute.mock.calls).toStrictEqual([["life", 0]]);
    expect(power.current.mode).toBe("per_point");
    expect(total.get(1)).toBe(powerColor(20, 20));
    expect(power.current.colors.get(1)).toBe(powerColor(5, 10));
    expect(power.current.colors.get(2)).toBe(powerColor(10, 10));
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

  it("loads both offence and defence stats in dual mode and toggles with togglePower", async () => {
    const compute = vi
      .fn<Compute>()
      .mockResolvedValueOnce({ ...result(1, 50), stat: "combined_dps" })
      .mockResolvedValueOnce({ ...result(2, 80), stat: "ehp" });
    const { result: power } = renderHook(() =>
      useNodePower({ allocMode: 0, compute, enabled: true, revision: "r1" }),
    );
    await act(async () => {
      power.current.togglePower?.();
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(power.current.selection).toBe(DUAL_POWER_SELECTION);
    expect(power.current.colors.get(1)).toBe(DUAL_POWER_COLORS.offence);
    expect(power.current.colors.get(2)).toBe(DUAL_POWER_COLORS.defence);
    act(() => {
      power.current.togglePower?.();
    });
    expect(power.current.selection).toBeUndefined();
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
      // The life of the demo build.
      baseline_value: 4210,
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
      baseline_value: 0,
      entries: [],
      max_abs_delta: 0,
      stat: "life",
    });
    expect(() => mockNodePower(build, "life", context)).toThrow(
      "weapon set passive allocation is only supported for PoE 2",
    );
  });
});
