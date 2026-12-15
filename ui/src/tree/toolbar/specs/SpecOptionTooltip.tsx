import type { JSX } from "react";
import type { LoadSpecTooltip } from "./use-spec-tooltip";
import { SpecTooltip } from "./SpecTooltip";
import { useSpecTooltip } from "./use-spec-tooltip";

interface SpecOptionTooltipProps {
  readonly load: LoadSpecTooltip;
  /** ID of the tree spec. */
  readonly id: number;
  readonly revision: string;
}

/** The tooltip of a tree spec in the tree spec drop-down, or nothing while it loads. */
function SpecOptionTooltip({
  load,
  id,
  revision,
}: SpecOptionTooltipProps): JSX.Element | undefined {
  const tooltip = useSpecTooltip(load, id, revision);
  if (tooltip === undefined) {
    return undefined;
  }
  return <SpecTooltip tooltip={tooltip} />;
}

export { SpecOptionTooltip };
