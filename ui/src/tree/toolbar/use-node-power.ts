import type { AllocMode, NodePowerResult, PowerStat } from "../../backend/types";
import { useEffect, useMemo, useState } from "react";
import type { NodePowerState } from "./NodePowerControl";
import type { PowerMode } from "../draw/node-power";
import { errorMessage } from "../../backend/ipc";
import { powerColors } from "../draw/node-power";

type ComputeNodePower = (stat: PowerStat, weaponSet: AllocMode) => Promise<NodePowerResult>;

interface NodePowerRequest {
  readonly compute: ComputeNodePower | undefined;
  /** The heatmap needs a build. Without one the selector hides. */
  readonly enabled: boolean;
  readonly allocMode: AllocMode;
  /** Changes with each build edit and allocation mode, so an old heatmap never shows. */
  readonly revision: string;
}

/** A settled request. `key` names the stat and revision it answers. */
interface Settled {
  readonly key: string;
  readonly result: NodePowerResult | undefined;
  readonly error: string;
}

interface NodePower {
  /** The compared stat. `undefined` when the heatmap is off. */
  readonly stat: PowerStat | undefined;
  readonly setStat: (stat: PowerStat | undefined) => void;
  /** The result of the current stat and revision. `undefined` while it loads or when off. */
  readonly result: NodePowerResult | undefined;
  /** The ring color of each candidate node of the current revision, scored in `mode`. */
  readonly colors: ReadonlyMap<number, string>;
  readonly mode: PowerMode;
  /** Whether the power report drawer is open. */
  readonly reportOpen: boolean;
  readonly setReportOpen: (open: boolean) => void;
  readonly loading: boolean;
  readonly error: string;
  /** The props of the selector. `undefined` when the heatmap is not available. */
  readonly control: NodePowerState | undefined;
}

function enabledCompute(request: NodePowerRequest): ComputeNodePower | undefined {
  if (request.enabled) {
    return request.compute;
  }
  return undefined;
}

type ControlSource = Pick<
  NodePower,
  "error" | "loading" | "mode" | "reportOpen" | "setReportOpen" | "setStat" | "stat"
> & { readonly setMode: (mode: PowerMode) => void };

function controlProps(available: boolean, power: ControlSource): NodePowerState | undefined {
  if (!available) {
    return undefined;
  }
  return {
    error: power.error,
    loading: power.loading,
    mode: power.mode,
    onMode: power.setMode,
    onReport: power.setReportOpen,
    onStat: power.setStat,
    reportOpen: power.reportOpen,
    stat: power.stat,
  };
}

/** The settled request of the current stat and revision, if any. */
function freshResult(
  active: boolean,
  settled: Settled | undefined,
  key: string,
): Settled | undefined {
  if (active && settled?.key === key) {
    return settled;
  }
  return undefined;
}

/** Requests the heatmap of `stat` for `key`. A request of an older key never settles. */
function usePowerRequest(
  request: NodePowerRequest,
  stat: PowerStat | undefined,
  key: string,
): Settled | undefined {
  const { allocMode } = request;
  const compute = enabledCompute(request);
  const [settled, setSettled] = useState<Settled>();
  useEffect(() => {
    let current = true;
    async function load(selected: PowerStat, run: ComputeNodePower): Promise<void> {
      try {
        const result = await run(selected, allocMode);
        if (current) {
          setSettled({ error: "", key, result });
        }
      } catch (error_) {
        if (current) {
          setSettled({ error: errorMessage(error_), key, result: undefined });
        }
      }
    }
    if (stat !== undefined && compute !== undefined) {
      void load(stat, compute);
    }
    return (): void => {
      current = false;
    };
  }, [allocMode, compute, key, stat]);
  return freshResult(stat !== undefined && compute !== undefined, settled, key);
}

/** The scoring mode of the rings and whether the power report drawer is open. */
function usePowerView(): Pick<NodePower, "mode" | "reportOpen" | "setReportOpen"> & {
  readonly setMode: (mode: PowerMode) => void;
} {
  const [mode, setMode] = useState<PowerMode>("total");
  const [reportOpen, setReportOpen] = useState(false);
  return { mode, reportOpen, setMode, setReportOpen };
}

/**
 * The power heatmap of the selected stat. A new revision drops older responses. A mode switch
 * rescales the rings without a new request.
 */
function useNodePower(request: NodePowerRequest): NodePower {
  const [stat, setStat] = useState<PowerStat>();
  const { mode, setMode, reportOpen, setReportOpen } = usePowerView();
  const fresh = usePowerRequest(request, stat, `${stat ?? "off"}:${request.revision}`);
  const result = fresh?.result;
  const colors = useMemo(() => powerColors(result, mode), [result, mode]);
  const error = fresh?.error ?? "";
  const loading = stat !== undefined && enabledCompute(request) !== undefined && !fresh;
  const available = request.enabled && request.compute !== undefined;
  const control = useMemo(
    () =>
      controlProps(available, {
        error,
        loading,
        mode,
        reportOpen,
        setMode,
        setReportOpen,
        setStat,
        stat,
      }),
    [available, error, loading, mode, reportOpen, setMode, setReportOpen, stat],
  );
  return {
    colors,
    control,
    error,
    loading,
    mode,
    reportOpen: reportOpen && available,
    result,
    setReportOpen,
    setStat,
    stat,
  };
}

export { useNodePower };
export type { NodePowerRequest };
