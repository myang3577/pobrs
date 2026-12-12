// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Node IDs, powers, depths, and weapon sets read clearer as literals.
/* oxlint-disable eslint/max-lines, eslint/no-magic-numbers */

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Each test renders once, so inline prop objects cost nothing.
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

import type {
  AllocMode,
  Game,
  NodePowerEntry,
  NodePowerRequest,
  NodePowerResult,
  PowerMetric,
} from "../../../backend/types";
import { act, fireEvent, render, renderHook, screen, within } from "@testing-library/react";
import { createDeferred, openTab, renderLoadedPoe1 } from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { DUAL_POWER_COLORS } from "../../draw/node-power";
import type { DepthChoice } from "./power-depth";
import { NodePowerControl } from "./NodePowerControl";
import type { NodePowerState } from "./NodePowerControl";
import { POWER_STAT_OPTIONS } from "./power-stats";
import { useNodePower } from "./use-node-power";

type Compute = (request: NodePowerRequest) => Promise<NodePowerResult>;

const LIFE: PowerMetric = { kind: "stat", stat: "Life" };

function entry(nodeId: number, power: number, defence: number | null = null): NodePowerEntry {
  return {
    allocated: false,
    defence,
    mastery_effect: null,
    node_id: nodeId,
    per_point: power,
    per_point_text: String(power),
    points: 1,
    power,
    power_text: String(power),
  };
}

function result(asked: NodePowerRequest, entries: readonly NodePowerEntry[]): NodePowerResult {
  return { clusters: [], entries, lower_is_better: false, request: asked };
}

function request(metric: PowerMetric, maxDepth: number | null = null): NodePowerRequest {
  return { max_depth: maxDepth, metric, weapon_set: 0 };
}

/** Control props with no-op actions, the heatmap shown, and a closed report. */
function controlState(overrides: Partial<NodePowerState>): NodePowerState {
  return {
    depth: { kind: "all" },
    error: "",
    game: "poe1",
    loading: false,
    metric: LIFE,
    onDepth: vi.fn<(depth: DepthChoice) => void>(),
    onMetric: vi.fn<(metric: PowerMetric) => void>(),
    onReport: vi.fn<(open: boolean) => void>(),
    onShown: vi.fn<(shown: boolean) => void>(),
    reportOpen: false,
    shown: true,
    ...overrides,
  };
}

function labels(game: Game): readonly string[] {
  return POWER_STAT_OPTIONS[game].map((option) => option.label);
}

function legendItems(): readonly (string | null)[] {
  return within(screen.getByRole("list", { name: "Power legend" }))
    .getAllByRole("listitem")
    .map((item) => item.textContent);
}

describe("node power stats", () => {
  it("lists upstream's stats of each game with the minion copies", () => {
    expect([labels("poe1").length, labels("poe2").length]).toStrictEqual([84, 96]);
    expect(labels("poe1").slice(0, 3)).toStrictEqual([
      "Offence/Defence",
      "Full DPS",
      "Combined DPS",
    ]);
    expect(labels("poe1").filter((label) => label.startsWith("Minion"))).toHaveLength(35);
  });

  it("keeps the stats of each game", () => {
    expect(labels("poe1")).toContain("Minion Life");
    expect([
      labels("poe1").includes("Spirit"),
      labels("poe1").includes("Minion Strength"),
    ]).toStrictEqual([false, false]);
    expect(labels("poe2")).toContain("Runic Ward");
    expect(
      POWER_STAT_OPTIONS.poe2.find((option) => option.label === "Life leech")?.metric,
    ).toStrictEqual({ kind: "stat", stat: "LifeLeechRateTotal" });
  });
});

describe("node power controls", () => {
  it("shows the heatmap, and lists the stats only while it shows", () => {
    const hidden = controlState({ shown: false });
    const { unmount } = render(<NodePowerControl power={hidden} />);
    fireEvent.click(screen.getByLabelText("Show Node Power:"));
    expect(hidden.onShown).toHaveBeenCalledWith(true);
    expect(screen.queryByLabelText("Node power stat")).toBeNull();
    expect(screen.queryByRole("list", { name: "Power legend" })).toBeNull();
    unmount();

    const shown = controlState({});
    render(<NodePowerControl power={shown} />);
    const select = screen.getByLabelText<HTMLSelectElement>("Node power stat");
    fireEvent.change(select, { target: { value: "MinionLife" } });
    expect(select.options).toHaveLength(84);
    expect(shown.onMetric).toHaveBeenCalledWith({ kind: "stat", stat: "MinionLife" });
  });

  it("chooses All, a preset, or a custom depth", () => {
    const power = controlState({});
    const { rerender } = render(<NodePowerControl power={power} />);
    const select = screen.getByLabelText<HTMLSelectElement>("Node power depth");

    expect([...select.options].map((option) => option.text)).toStrictEqual([
      "All",
      "5",
      "10",
      "15",
      "Custom",
    ]);
    fireEvent.change(select, { target: { value: "10" } });
    fireEvent.change(select, { target: { value: "Custom" } });
    expect(screen.queryByLabelText("Custom node power depth")).toBeNull();
    rerender(<NodePowerControl power={{ ...power, depth: { depth: 0, kind: "custom" } }} />);
    fireEvent.change(screen.getByLabelText("Custom node power depth"), {
      target: { value: "7a" },
    });

    expect(vi.mocked(power.onDepth).mock.calls).toStrictEqual([
      [{ depth: 10, kind: "preset" }],
      [{ depth: 0, kind: "custom" }],
      [{ depth: 7, kind: "custom" }],
    ]);
  });

  it("names the report button by the state of the report", () => {
    const power = controlState({ reportOpen: true });
    render(<NodePowerControl power={power} />);
    fireEvent.click(screen.getByRole("button", { name: "Hide Power Report" }));
    expect(power.onReport).toHaveBeenCalledWith(false);
  });

  it("shows the legend of each metric and the request state", () => {
    const { unmount } = render(
      <NodePowerControl power={controlState({ metric: { kind: "offence_defence" } })} />,
    );
    expect(legendItems()).toStrictEqual(["Offence", "Both", "Defence"]);
    unmount();

    render(<NodePowerControl power={controlState({ error: "no data", loading: true })} />);
    expect(legendItems()).toStrictEqual(["Negative", "Zero", "Positive"]);
    expect(screen.getByRole("status").textContent).toBe("Calculating power…");
    expect(screen.getByRole("alert").textContent).toBe("Power failed: no data");
  });
});

interface HookProps {
  readonly revision: string;
  readonly allocMode: AllocMode;
}

function renderPower(
  compute: Compute,
  game: Game = "poe1",
): ReturnType<typeof renderHook<ReturnType<typeof useNodePower>, HookProps>> {
  const initialProps: HookProps = { allocMode: 0, revision: "r1" };
  return renderHook(
    ({ revision, allocMode }: HookProps) =>
      useNodePower({ allocMode, compute, enabled: true, game, revision }),
    { initialProps },
  );
}

describe("node power requests", () => {
  it("requests Offence/Defence with the depth of the game when the heatmap shows", async () => {
    const compute = vi.fn<Compute>().mockImplementation(async (each) => {
      await Promise.resolve();
      return result(each, []);
    });
    const poe1 = renderPower(compute);
    const poe2 = renderPower(compute, "poe2");
    expect(compute).not.toHaveBeenCalled();

    await act(async () => {
      poe1.result.current.control?.onShown(true);
      poe2.result.current.control?.onShown(true);
      await Promise.resolve();
    });

    expect(compute.mock.calls).toStrictEqual([
      [request({ kind: "offence_defence" })],
      [request({ kind: "offence_defence" }, 5)],
    ]);
    expect(poe1.result.current.label).toBe("Offence/Defence");
  });

  it("drops stale responses when the revision, the allocation mode, or the stat changes", async () => {
    const first = createDeferred<NodePowerResult>();
    const second = createDeferred<NodePowerResult>();
    const compute = vi
      .fn<Compute>()
      .mockReturnValueOnce(first.promise)
      .mockReturnValueOnce(second.promise);
    const { result: power, rerender } = renderPower(compute);
    act(() => {
      power.current.control?.onMetric(LIFE);
    });
    rerender({ allocMode: 1, revision: "r2" });
    await act(async () => {
      first.resolve(result(request(LIFE), [entry(7, 5)]));
      await first.promise;
    });
    const between = [power.current.loading, power.current.colors.size];
    await act(async () => {
      second.resolve(result({ ...request(LIFE), weapon_set: 1 }, [entry(9, -2)]));
      await second.promise;
    });

    expect(compute.mock.calls).toStrictEqual([
      [request(LIFE)],
      [{ ...request(LIFE), weapon_set: 1 }],
    ]);
    expect(between).toStrictEqual([true, 0]);
    expect([...power.current.colors.keys()]).toStrictEqual([9]);
  });

  it("asks again for a new depth", async () => {
    const compute = vi.fn<Compute>().mockImplementation(async (each) => {
      await Promise.resolve();
      return result(each, []);
    });
    const { result: power } = renderPower(compute);
    await act(async () => {
      power.current.control?.onMetric(LIFE);
      await Promise.resolve();
    });
    await act(async () => {
      power.current.control?.onDepth({ depth: 15, kind: "preset" });
      await Promise.resolve();
    });
    expect(compute.mock.calls).toStrictEqual([[request(LIFE)], [request(LIFE, 15)]]);
  });

  it("reports a failure, clears it when hidden, and hides the report with the heatmap", async () => {
    const compute = vi.fn<Compute>().mockRejectedValue(new Error("game data is not loaded"));
    const { result: power } = renderPower(compute);
    await act(async () => {
      power.current.control?.onMetric(LIFE);
      power.current.setReportOpen(true);
      await Promise.resolve();
    });
    const failed = power.current.error;
    act(() => {
      power.current.togglePower?.();
    });
    const hidden = renderHook(() =>
      useNodePower({ allocMode: 0, compute, enabled: false, game: "poe1", revision: "r1" }),
    );

    expect(failed).toBe("game data is not loaded");
    expect([power.current.error, power.current.loading, power.current.reportOpen]).toStrictEqual([
      "",
      false,
      false,
    ]);
    expect(hidden.result.current.control).toBeUndefined();
  });

  it("colors the unallocated nodes by offence and defence", async () => {
    const compute = vi
      .fn<Compute>()
      .mockResolvedValue(
        result(request({ kind: "offence_defence" }), [
          entry(1, 0.5, 0),
          entry(2, 0, 0.8),
          { ...entry(3, 0.5, 0), allocated: true },
        ]),
      );
    const { result: power } = renderPower(compute);
    await act(async () => {
      power.current.togglePower?.();
      await Promise.resolve();
    });

    expect(power.current.colors.get(1)).toBe(DUAL_POWER_COLORS.offence);
    expect(power.current.colors.get(2)).toBe(DUAL_POWER_COLORS.defence);
    expect(power.current.colors.has(3)).toBe(false);
  });
});

describe("tree power heatmap in the app", () => {
  it("calculates the heatmap of the chosen stat for the active build", async () => {
    const client = await renderLoadedPoe1();
    const compute = vi.spyOn(client, "computeNodePower");
    openTab("Tree");

    fireEvent.click(await screen.findByLabelText("Show Node Power:"));
    fireEvent.change(await screen.findByLabelText("Node power stat"), {
      target: { value: "Life" },
    });

    await vi.waitFor(() => {
      expect(screen.queryByText("Calculating power…")).toBeNull();
    });
    expect(compute.mock.calls.at(-1)).toStrictEqual([request(LIFE)]);
    expect(screen.getByRole("list", { name: "Power legend" })).toBeInstanceOf(HTMLElement);
    expect(screen.queryByText(/Power failed/u)).toBeNull();
  });
});
