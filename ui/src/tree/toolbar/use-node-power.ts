import type { AllocMode, NodePowerResult, PowerStat } from "../../backend/types";
import type { NodePowerState, PowerSelection } from "./NodePowerControl";
import { dualPowerColors, powerColors } from "../draw/node-power";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { DUAL_POWER_SELECTION } from "./NodePowerControl";
import type { PowerMode } from "../draw/node-power";
import { errorMessage } from "../../backend/ipc";

type ComputeNodePower = (stat: PowerStat, weaponSet: AllocMode) => Promise<NodePowerResult>;

interface NodePowerRequest {
  readonly compute: ComputeNodePower | undefined;
  /** The heatmap needs a build. Without one the selector hides. */
  readonly enabled: boolean;
  readonly allocMode: AllocMode;
  /** Changes with each build edit and allocation mode, so an old heatmap never shows. */
  readonly revision: string;
}

/** A settled request. `key` names the selection and revision it answers. */
interface Settled {
  readonly key: string;
  readonly result: NodePowerResult | undefined;
  readonly defence: NodePowerResult | undefined;
  readonly error: string;
}

interface NodePower {
  /** Single stat exposed to the power report drawer and tooltips. */
  readonly stat: PowerStat | undefined;
  /** Active heatmap selection, including dual Offence / Defence mode. */
  readonly selection: PowerSelection | undefined;
  readonly setStat: (stat: PowerSelection | undefined) => void;
  /** Toggles node power on or off when available, restoring the last selected mode. */
  readonly togglePower: (() => void) | undefined;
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

interface ControlSource {
  readonly error: string;
  readonly loading: boolean;
  readonly mode: PowerMode;
  readonly reportOpen: boolean;
  readonly selection: PowerSelection | undefined;
  readonly setMode: (mode: PowerMode) => void;
  readonly setReportOpen: (open: boolean) => void;
  readonly setStat: (stat: PowerSelection | undefined) => void;
}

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
    stat: power.selection,
  };
}

/** The settled request of the current selection and revision, if any. */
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

const EMPTY_ENTRY_COUNT = 0;

async function fetchWithFallback(
  run: ComputeNodePower,
  stats: readonly [PowerStat, PowerStat],
  allocMode: AllocMode,
): Promise<NodePowerResult> {
  const [primary, fallback] = stats;
  const first = await run(primary, allocMode);
  if (first.entries.length > EMPTY_ENTRY_COUNT) {
    return first;
  }
  return run(fallback, allocMode);
}

async function loadSelection(
  selected: PowerSelection,
  run: ComputeNodePower,
  allocMode: AllocMode,
): Promise<{ readonly result: NodePowerResult; readonly defence: NodePowerResult | undefined }> {
  if (selected === DUAL_POWER_SELECTION) {
    // Run offence first so the backend populates its multi-stat batch cache for the defence read.
    const offence = await fetchWithFallback(run, ["combined_dps", "dps"], allocMode);
    const defence = await fetchWithFallback(run, ["ehp", "life"], allocMode);
    return { defence, result: offence };
  }
  return { defence: undefined, result: await run(selected, allocMode) };
}

/** Requests the heatmap of `selection` for `key`. A request of an older key never settles. */
function usePowerRequest(
  request: NodePowerRequest,
  selection: PowerSelection | undefined,
  key: string,
): Settled | undefined {
  const { allocMode } = request;
  const compute = enabledCompute(request);
  const [settled, setSettled] = useState<Settled>();
  useEffect(() => {
    let current = true;
    async function load(selected: PowerSelection, run: ComputeNodePower): Promise<void> {
      try {
        const loaded = await loadSelection(selected, run, allocMode);
        if (current) {
          setSettled({ defence: loaded.defence, error: "", key, result: loaded.result });
        }
      } catch (error_) {
        if (current) {
          setSettled({ defence: undefined, error: errorMessage(error_), key, result: undefined });
        }
      }
    }
    if (selection !== undefined && compute !== undefined) {
      void load(selection, compute);
    }
    return (): void => {
      current = false;
    };
  }, [allocMode, compute, key, selection]);
  return freshResult(selection !== undefined && compute !== undefined, settled, key);
}

/** The scoring mode of the rings and whether the power report drawer is open. */
function usePowerView(): Pick<NodePower, "mode" | "reportOpen" | "setReportOpen"> & {
  readonly setMode: (mode: PowerMode) => void;
} {
  const [mode, setMode] = useState<PowerMode>("total");
  const [reportOpen, setReportOpen] = useState(false);
  return { mode, reportOpen, setMode, setReportOpen };
}

function reportStatOf(
  selection: PowerSelection | undefined,
  result: NodePowerResult | undefined,
): PowerStat | undefined {
  if (selection === DUAL_POWER_SELECTION) {
    return result?.stat ?? "combined_dps";
  }
  return selection;
}

function colorsOf(
  selection: PowerSelection | undefined,
  fresh: Settled | undefined,
  mode: PowerMode,
): ReadonlyMap<number, string> {
  if (selection === DUAL_POWER_SELECTION) {
    return dualPowerColors(fresh?.result, fresh?.defence, mode);
  }
  return powerColors(fresh?.result, mode);
}

const OFF_SELECTION: PowerSelection | undefined = undefined;

function usePowerSelection(): {
  readonly selection: PowerSelection | undefined;
  readonly setStat: (next: PowerSelection | undefined) => void;
  readonly togglePower: () => void;
} {
  const [selection, setSelection] = useState<PowerSelection>();
  const lastSelectionRef = useRef<PowerSelection>(DUAL_POWER_SELECTION);
  const setStat = useCallback((next: PowerSelection | undefined) => {
    if (next !== undefined) {
      lastSelectionRef.current = next;
    }
    setSelection(next);
  }, []);
  const togglePower = useCallback(() => {
    setSelection((current) => {
      if (current === undefined) {
        return lastSelectionRef.current;
      }
      lastSelectionRef.current = current;
      return OFF_SELECTION;
    });
  }, []);
  return { selection, setStat, togglePower };
}

function enabledToggle(available: boolean, toggle: () => void): (() => void) | undefined {
  if (available) {
    return toggle;
  }
  return undefined;
}

/**
 * The power heatmap of the selected stat or dual Offence / Defence mode. A new revision drops
 * older responses. A mode switch rescales the rings without a new request.
 */
function useNodePower(request: NodePowerRequest): NodePower {
  const { selection, setStat, togglePower } = usePowerSelection();
  const { mode, setMode, reportOpen, setReportOpen } = usePowerView();
  const fresh = usePowerRequest(request, selection, `${selection ?? "off"}:${request.revision}`);
  const colors = useMemo(() => colorsOf(selection, fresh, mode), [fresh, mode, selection]);
  const error = fresh?.error ?? "";
  const loading = selection !== undefined && enabledCompute(request) !== undefined && !fresh;
  const available = request.enabled && request.compute !== undefined;
  const control = useMemo(
    () =>
      controlProps(available, {
        error,
        loading,
        mode,
        reportOpen,
        selection,
        setMode,
        setReportOpen,
        setStat,
      }),
    [available, error, loading, mode, reportOpen, selection, setMode, setReportOpen, setStat],
  );
  return {
    colors,
    control,
    error,
    loading,
    mode,
    reportOpen: reportOpen && available,
    result: fresh?.result,
    selection,
    setReportOpen,
    setStat,
    stat: reportStatOf(selection, fresh?.result),
    togglePower: enabledToggle(available, togglePower),
  };
}

export { useNodePower };
export type { NodePowerRequest };
