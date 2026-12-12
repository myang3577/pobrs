// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, and events are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { useMemo, useState } from "react";
import type { JSX } from "react";
import type { LoadSpecTooltip } from "./use-spec-tooltip";
import { SetSelector } from "../../../tabs/sets/SetSelector";
import type { SetSelectorProps } from "../../../tabs/sets/SetSelector";
import { SpecTooltip } from "./SpecTooltip";
import type { TreeSpecHandlers } from "../../overlay/tools/TreeSpecBar";
import { useSpecTooltip } from "./use-spec-tooltip";

const MANAGE_LABEL = "Manage trees... (Ctrl+M)";

function manageEntryOf(onOpen: (() => void) | undefined): SetSelectorProps["manage"] {
  if (onOpen === undefined) {
    return undefined;
  }
  return { label: MANAGE_LABEL, onOpen };
}

function hoveredSpec(hovered: boolean, specs: TreeSpecHandlers): number | undefined {
  if (!hovered) {
    return undefined;
  }
  return specs.active;
}

/**
 * The spec list with the tooltip of the active spec while the pointer is over the list, like the
 * hover tooltip of upstream's tree drop-down.
 */
function SpecSelect({
  specs,
  onManageSpecs,
  loadSpecTooltip,
  revision,
}: {
  readonly specs: TreeSpecHandlers;
  readonly onManageSpecs: (() => void) | undefined;
  readonly loadSpecTooltip: LoadSpecTooltip | undefined;
  readonly revision: string;
}): JSX.Element {
  const [hovered, setHovered] = useState(false);
  const tooltip = useSpecTooltip(loadSpecTooltip, hoveredSpec(hovered, specs), revision);
  const manage = useMemo(() => manageEntryOf(onManageSpecs), [onManageSpecs]);
  return (
    <div
      className="spec-select-anchor"
      onMouseOver={(event) => {
        setHovered(event.target instanceof HTMLSelectElement);
      }}
      onFocus={(event) => {
        setHovered(event.target instanceof HTMLSelectElement);
      }}
      onMouseLeave={() => {
        setHovered(false);
      }}
      onBlur={() => {
        setHovered(false);
      }}
    >
      <SetSelector
        kind="tree_spec"
        label="Tree Spec"
        sets={specs.sets}
        active={specs.active}
        onSelect={specs.handleSelect}
        onCreate={specs.handleCreate}
        onDuplicate={specs.handleDuplicate}
        onRename={specs.handleRename}
        onDelete={specs.handleDelete}
        onMove={specs.handleMove}
        confirmDelete
        manage={manage}
      />
      {hovered && tooltip !== undefined && (
        <div className="spec-select-tooltip" role="tooltip">
          <SpecTooltip tooltip={tooltip} />
        </div>
      )}
    </div>
  );
}

export { SpecSelect };
