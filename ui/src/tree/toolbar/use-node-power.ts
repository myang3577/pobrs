import type { AllocMode, NodePowerResult, PowerStat } from "../../backend/types";
import { useEffect, useMemo, useState } from "react";
import type { NodePowerState } from "./NodePowerControl";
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
  /** The ring color of each candidate node of the current revision. */
  readonly colors: ReadonlyMap<number, string>;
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

function controlProps(
  available: boolean,
  power: Pick<NodePower, "error" | "loading" | "setStat" | "stat">,
): NodePowerState | undefined {
  if (!available) {
    return undefined;
  }
  return { error: power.error, loading: power.loading, onStat: power.setStat, stat: power.stat };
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

/** The power heatmap of the selected stat. A new revision drops older responses. */
function useNodePower(request: NodePowerRequest): NodePower {
  const [stat, setStat] = useState<PowerStat>();
  const fresh = usePowerRequest(request, stat, `${stat ?? "off"}:${request.revision}`);
  const colors = useMemo(() => powerColors(fresh?.result), [fresh]);
  const error = fresh?.error ?? "";
  const loading = stat !== undefined && enabledCompute(request) !== undefined && !fresh;
  const available = request.enabled && request.compute !== undefined;
  const control = useMemo(
    () => controlProps(available, { error, loading, setStat, stat }),
    [available, error, loading, stat],
  );
  return { colors, control, error, loading, setStat, stat };
}

export { useNodePower };
