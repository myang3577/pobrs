// The compare power report of a stat. It calculates again when either build changes, as upstream
// `RunComparePowerReport` does.

import type { BuildView, ComparePowerCategories, ComparePowerReport } from "../../../backend/types";
import { useEffect, useState } from "react";
import type { Workbench } from "../../../state/use-workbench";
import { errorMessage } from "../../../backend/ipc";

interface PowerRequest {
  readonly index: number;
  /** Output name of the stat. Empty when no metric is selected. */
  readonly stat: string;
  readonly categories: ComparePowerCategories;
  /** The active build. A new one calculates again. */
  readonly primary: BuildView;
  /** The compared build. A new one calculates again. */
  readonly compared: BuildView;
}

type PowerState =
  | { readonly status: "idle" }
  | { readonly status: "loading" }
  | { readonly status: "error"; readonly message: string }
  | { readonly status: "ready"; readonly report: ComparePowerReport };

interface PowerResult {
  readonly request: PowerRequest;
  readonly state: PowerState;
}

const IDLE: PowerState = { status: "idle" };
const LOADING: PowerState = { status: "loading" };

/** The report of `request`. A result of an older request does not show. */
function useComparePower(compare: Workbench["compare"], request: PowerRequest): PowerState {
  const [result, setResult] = useState<PowerResult>();
  const { categories, compared, index, primary, stat } = request;
  useEffect(() => {
    let current = stat !== "";
    const asked = { categories, compared, index, primary, stat };
    async function load(): Promise<void> {
      let state: PowerState = LOADING;
      try {
        state = {
          report: await compare.comparePowerReport(index, stat, categories),
          status: "ready",
        };
      } catch (error) {
        state = { message: errorMessage(error), status: "error" };
      }
      if (current) {
        setResult({ request: asked, state });
      }
    }
    if (current) {
      void load();
    }
    return (): void => {
      current = false;
    };
  }, [categories, compare, compared, index, primary, stat]);
  if (stat === "") {
    return IDLE;
  }
  const same =
    result !== undefined &&
    result.request.stat === stat &&
    result.request.index === index &&
    result.request.categories === categories &&
    result.request.primary === primary &&
    result.request.compared === compared;
  if (same) {
    return result.state;
  }
  return LOADING;
}

export { useComparePower };
