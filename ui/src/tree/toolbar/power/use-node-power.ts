import type {
  AllocMode,
  Game,
  NodePowerRequest,
  NodePowerResult,
  PowerMetric,
} from "../../../backend/types";
import { DEFAULT_DEPTH, depthLimit } from "./power-depth";
import { OFFENCE_DEFENCE, metricLabel } from "./power-stats";
import { useCallback, useEffect, useMemo, useState } from "react";
import type { DepthChoice } from "./power-depth";
import type { NodePowerState } from "./NodePowerControl";
import { errorMessage } from "../../../backend/ipc";
import { heatmapColors } from "../../draw/node-power";

type ComputeNodePower = (request: NodePowerRequest) => Promise<NodePowerResult>;

interface NodePowerOptions {
  readonly compute: ComputeNodePower | undefined;
  /** The heatmap needs a build. Without one the controls hide. */
  readonly enabled: boolean;
  readonly game: Game;
  readonly allocMode: AllocMode;
  /** Changes with each build edit, so an old heatmap never shows. */
  readonly revision: string;
}

/** A settled request. `key` names the request and revision it answers. */
interface Settled {
  readonly key: string;
  readonly result: NodePowerResult | undefined;
  readonly error: string;
}

interface NodePower {
  /** Whether the heatmap shows ("Show Node Power"). */
  readonly shown: boolean;
  /** The measured stat. */
  readonly metric: PowerMetric;
  /** The label of the measured stat. */
  readonly label: string;
  /** Turns the heatmap on or off when it is available. */
  readonly togglePower: (() => void) | undefined;
  /** The result of the current request and revision. `undefined` while it loads or when off. */
  readonly result: NodePowerResult | undefined;
  /** The ring color of each unallocated node of the current result. */
  readonly colors: ReadonlyMap<number, string>;
  /** Whether the power report drawer is open. */
  readonly reportOpen: boolean;
  readonly setReportOpen: (open: boolean) => void;
  readonly loading: boolean;
  readonly error: string;
  /** The props of the controls. `undefined` when the heatmap is not available. */
  readonly control: NodePowerState | undefined;
}

function enabledCompute(options: NodePowerOptions): ComputeNodePower | undefined {
  if (options.enabled) {
    return options.compute;
  }
  return undefined;
}

function shownCompute(
  shown: boolean,
  compute: ComputeNodePower | undefined,
): ComputeNodePower | undefined {
  if (shown) {
    return compute;
  }
  return undefined;
}

function controlProps(available: boolean, state: NodePowerState): NodePowerState | undefined {
  if (available) {
    return state;
  }
  return undefined;
}

function enabledToggle(available: boolean, toggle: () => void): (() => void) | undefined {
  if (available) {
    return toggle;
  }
  return undefined;
}

/** The settled request of the current key, if any. */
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

/** Requests `request` for `key` while `run` is defined. A request of an older key never settles. */
function usePowerRequest(
  run: ComputeNodePower | undefined,
  request: NodePowerRequest,
  key: string,
): Settled | undefined {
  const [settled, setSettled] = useState<Settled>();
  useEffect(() => {
    let current = true;
    async function load(compute: ComputeNodePower): Promise<void> {
      try {
        const result = await compute(request);
        if (current) {
          setSettled({ error: "", key, result });
        }
      } catch (error_) {
        if (current) {
          setSettled({ error: errorMessage(error_), key, result: undefined });
        }
      }
    }
    if (run !== undefined) {
      void load(run);
    }
    return (): void => {
      current = false;
    };
  }, [key, request, run]);
  return freshResult(run !== undefined, settled, key);
}

/** The choices of the controls: shown, stat, depth, and the report drawer. */
interface PowerChoices {
  readonly shown: boolean;
  readonly changeShown: (shown: boolean) => void;
  readonly metric: PowerMetric;
  readonly chooseMetric: (metric: PowerMetric) => void;
  readonly depth: DepthChoice | undefined;
  readonly setDepth: (depth: DepthChoice) => void;
  readonly reportOpen: boolean;
  readonly setReportOpen: (open: boolean) => void;
}

function usePowerChoices(): PowerChoices {
  const [shown, setShown] = useState(false);
  const [metric, setMetric] = useState<PowerMetric>(OFFENCE_DEFENCE.metric);
  const [depth, setDepth] = useState<DepthChoice>();
  const [reportOpen, setReportOpen] = useState(false);
  const changeShown = useCallback((next: boolean) => {
    setShown(next);
    // Hiding the heatmap hides the report too, as upstream does.
    if (!next) {
      setReportOpen(false);
    }
  }, []);
  // A stat choice shows the heatmap (`TreeTab:SetPowerCalc`).
  const chooseMetric = useCallback((next: PowerMetric) => {
    setMetric(next);
    setShown(true);
  }, []);
  return { changeShown, chooseMetric, depth, metric, reportOpen, setDepth, setReportOpen, shown };
}

/** The request of the choices. A depth that the user did not choose is the one of the game. */
function useRequest(choices: PowerChoices, options: NodePowerOptions): NodePowerRequest {
  const depth = choices.depth ?? DEFAULT_DEPTH[options.game];
  const { metric } = choices;
  const { allocMode } = options;
  return useMemo(
    () => ({ max_depth: depthLimit(depth), metric, weapon_set: allocMode }),
    [allocMode, depth, metric],
  );
}

/** The props of the controls, or `undefined` when the heatmap is not available. */
function useControl(
  available: boolean,
  choices: PowerChoices,
  state: Pick<NodePowerState, "error" | "game" | "loading">,
): NodePowerState | undefined {
  const { changeShown, chooseMetric, depth, metric, reportOpen, setDepth, setReportOpen, shown } =
    choices;
  const { error, game, loading } = state;
  return useMemo(
    () =>
      controlProps(available, {
        depth: depth ?? DEFAULT_DEPTH[game],
        error,
        game,
        loading,
        metric,
        onDepth: setDepth,
        onMetric: chooseMetric,
        onReport: setReportOpen,
        onShown: changeShown,
        reportOpen,
        shown,
      }),
    [
      available,
      changeShown,
      chooseMetric,
      depth,
      error,
      game,
      loading,
      metric,
      reportOpen,
      setDepth,
      setReportOpen,
      shown,
    ],
  );
}

/** The error of the settled request, and whether a request runs. */
function requestStatus(
  run: ComputeNodePower | undefined,
  fresh: Settled | undefined,
): { readonly error: string; readonly loading: boolean } {
  return { error: fresh?.error ?? "", loading: run !== undefined && fresh === undefined };
}

/** Shows the heatmap, or hides it. */
function useToggle(choices: PowerChoices): () => void {
  const { changeShown, shown } = choices;
  return useCallback(() => {
    changeShown(!shown);
  }, [changeShown, shown]);
}

/**
 * The node power heatmap of the selected stat, depth, and allocation mode. A new revision drops
 * older responses.
 */
function useNodePower(options: NodePowerOptions): NodePower {
  const choices = usePowerChoices();
  const request = useRequest(choices, options);
  const compute = enabledCompute(options);
  const run = shownCompute(choices.shown, compute);
  const fresh = usePowerRequest(run, request, `${JSON.stringify(request)}:${options.revision}`);
  const colors = useMemo(() => heatmapColors(fresh?.result), [fresh]);
  const { error, loading } = requestStatus(run, fresh);
  const control = useControl(compute !== undefined, choices, {
    error,
    game: options.game,
    loading,
  });
  const togglePower = useToggle(choices);
  return {
    colors,
    control,
    error,
    label: metricLabel(options.game, choices.metric),
    loading,
    metric: choices.metric,
    reportOpen: choices.reportOpen && compute !== undefined,
    result: fresh?.result,
    setReportOpen: choices.setReportOpen,
    shown: choices.shown,
    togglePower: enabledToggle(compute !== undefined, togglePower),
  };
}

export { useNodePower };
export type { NodePowerOptions };
