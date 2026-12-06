// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Node IDs, deltas, and weapon sets read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Each test renders once, so inline prop objects cost nothing.
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

import type { AllocMode, NodePowerResult, PowerStat } from "../../backend/types";
import { act, fireEvent, render, renderHook, screen, within } from "@testing-library/react";
import { createDeferred, openTab, renderLoadedPoe1 } from "../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { NodePowerControl } from "./NodePowerControl";
import { useNodePower } from "./use-node-power";

type Compute = (stat: PowerStat, weaponSet: AllocMode) => Promise<NodePowerResult>;

interface HookProps {
  readonly revision: string;
  readonly allocMode: AllocMode;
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
    await act(async () => {
      first.resolve(result(7, 5));
      await first.promise;
    });
    const staleState = [power.current.loading, power.current.colors.size];
    await act(async () => {
      second.resolve(result(9, -2));
      await second.promise;
    });

    expect(compute.mock.calls).toStrictEqual([
      ["life", 0],
      ["life", 1],
    ]);
    expect(staleState).toStrictEqual([true, 0]);
    expect(power.current.loading).toBe(false);
    expect([...power.current.colors.keys()]).toStrictEqual([9]);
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
});
