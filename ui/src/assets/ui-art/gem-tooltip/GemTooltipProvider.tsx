import { GemTooltipContext, createGemTooltipLoader } from "./gem-tooltip-loader";
import type { JSX, ReactNode } from "react";
import type { GemTooltipFetch } from "./gem-tooltip-loader";
import { useState } from "react";

interface GemTooltipProviderProps {
  readonly getGemTooltip: GemTooltipFetch;
  /** Changes on game-data reload so cached tooltips clear explicitly. */
  readonly revision?: number | string | undefined;
  readonly children?: ReactNode | undefined;
}

interface LoaderState {
  readonly getGemTooltip: GemTooltipFetch;
  readonly loader: ReturnType<typeof createGemTooltipLoader>;
  readonly revision: number | string | undefined;
}

/**
 * Gives the gem hover cards below one tooltip cache. A new fetch function or revision clears it.
 */
function GemTooltipProvider({
  getGemTooltip,
  revision,
  children,
}: GemTooltipProviderProps): JSX.Element {
  const [state, setState] = useState<LoaderState>(() => ({
    getGemTooltip,
    loader: createGemTooltipLoader(getGemTooltip),
    revision,
  }));
  if (state.getGemTooltip !== getGemTooltip || state.revision !== revision) {
    setState({
      getGemTooltip,
      loader: createGemTooltipLoader(getGemTooltip),
      revision,
    });
  }
  return <GemTooltipContext value={state.loader}>{children}</GemTooltipContext>;
}

export { GemTooltipProvider };
