import { GemTooltipContext, createGemTooltipLoader } from "./gem-tooltip-loader";
import type { JSX, ReactNode } from "react";
import type { GemTooltipFetch } from "./gem-tooltip-loader";
import { useMemo } from "react";

interface GemTooltipProviderProps {
  readonly getGemTooltip: GemTooltipFetch;
  readonly children?: ReactNode | undefined;
}

/** Gives the gem hover cards below one tooltip cache. A new fetch function clears it. */
function GemTooltipProvider({ getGemTooltip, children }: GemTooltipProviderProps): JSX.Element {
  const loader = useMemo(() => createGemTooltipLoader(getGemTooltip), [getGemTooltip]);
  return <GemTooltipContext value={loader}>{children}</GemTooltipContext>;
}

export { GemTooltipProvider };
