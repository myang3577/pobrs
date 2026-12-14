import "./specs.css";
import type { JSX, ReactNode } from "react";
import { useCallback, useMemo } from "react";
import type { LoadSpecTooltip } from "./use-spec-tooltip";
import { SetDropdown } from "../../../tabs/sets/SetDropdown";
import { SetSelector } from "../../../tabs/sets/SetSelector";
import { SpecOptionTooltip } from "./SpecOptionTooltip";
import type { TreeSpecSummary } from "../../../backend/types";
import { specListText } from "./spec-row";

const MANAGE_LABEL = "Manage trees... (ctrl-m)";

interface SpecSelectProps {
  readonly sets: readonly TreeSpecSummary[];
  readonly active: number;
  readonly onSelect: (id: number) => Promise<boolean>;
  readonly onManageSpecs: (() => void) | undefined;
  readonly loadSpecTooltip: LoadSpecTooltip | undefined;
  readonly revision: string;
}

function manageLabelOf(onManageSpecs: (() => void) | undefined): string | undefined {
  if (onManageSpecs === undefined) {
    return undefined;
  }
  return MANAGE_LABEL;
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
  const displaySets = useMemo(
    () => sets.map((set) => ({ id: set.id, title: specListText(set) })),
    [sets],
  );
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
    <SetSelector label="">
      <SetDropdown
        active={active}
        closedTooltip
        label="Tree Spec"
        manageLabel={manageLabelOf(onManageSpecs)}
        sets={displaySets}
        onManageSpecs={onManageSpecs}
        onSelect={onSelect}
        renderTooltip={renderTooltip}
      />
    </SetSelector>
  );
}

export { MANAGE_LABEL, SpecSelect };
