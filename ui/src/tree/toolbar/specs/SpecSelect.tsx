import "./specs.css";
import type { JSX, ReactNode } from "react";
import type { LoadSpecTooltip } from "./use-spec-tooltip";
import { SetDropdown } from "../../../tabs/sets/SetDropdown";
import type { SetSelection } from "../../../tabs/sets/use-set-dropdown";
import { SetSelector } from "../../../tabs/sets/SetSelector";
import { SpecOptionTooltip } from "./SpecOptionTooltip";
import { useCallback } from "react";

interface SpecSelectProps extends SetSelection {
  readonly loadSpecTooltip: LoadSpecTooltip | undefined;
  readonly revision: string;
}

/** The tree spec drop-down of the tree bar, with a tooltip for each spec. */
function SpecSelect({
  active,
  loadSpecTooltip,
  onManageSpecs,
  onSelect,
  revision,
  sets,
}: SpecSelectProps): JSX.Element {
  const renderTooltip = useCallback(
    (id: number): ReactNode => {
      if (loadSpecTooltip === undefined) {
        return undefined;
      }
      return <SpecOptionTooltip load={loadSpecTooltip} id={id} revision={revision} />;
    },
    [loadSpecTooltip, revision],
  );
  return (
    <SetSelector label="Tree Spec">
      <SetDropdown
        active={active}
        closedTooltip
        label="Tree Spec"
        manageLabel="Manage trees... (Ctrl+M)"
        sets={sets}
        onManageSpecs={onManageSpecs}
        onSelect={onSelect}
        renderTooltip={renderTooltip}
      />
    </SetSelector>
  );
}

export { SpecSelect };
