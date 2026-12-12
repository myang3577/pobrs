// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import "./specs.css";
import type { JSX } from "react";
import type { LoadSpecTooltip } from "./use-spec-tooltip";
import { Modal } from "../../../header/modals/Modal";
import { SpecActions } from "./SpecActions";
import { SpecList } from "./SpecList";
import { SpecTooltip } from "./SpecTooltip";
import type { TreeSpecHandlers } from "../../overlay/tools/TreeSpecBar";
import type { TreeSpecRow } from "../../../backend/types/tree/specs";
import { TreeUrlPopover } from "../../overlay/tools/TreeUrlPopover";
import { useSpecTooltip } from "./use-spec-tooltip";
import { useState } from "react";

/** The tree URL export and import of the manager. */
interface TreeUrlTools {
  readonly buildRevision: number;
  readonly onExportUrl: () => Promise<string>;
  readonly onImportUrl: (url: string, title: string) => Promise<string | undefined>;
}

interface TreeSpecManagerProps {
  readonly specs: TreeSpecHandlers;
  /** The rows of the list. `undefined` while they load. */
  readonly rows: readonly TreeSpecRow[] | undefined;
  readonly loadTooltip: LoadSpecTooltip | undefined;
  /** Changes with each edit of the build, so the tooltips reload. */
  readonly revision: string;
  /** The tree import and export. Absent without a build. */
  readonly urlTools: TreeUrlTools | undefined;
  readonly onClose: () => void;
}

/** The Import Tree and Export Tree tools of upstream's popup. */
function renderUrlTools(urlTools: TreeUrlTools | undefined): JSX.Element | undefined {
  if (urlTools === undefined) {
    return undefined;
  }
  const { buildRevision, onExportUrl, onImportUrl } = urlTools;
  return (
    <TreeUrlPopover
      buildRevision={buildRevision}
      onExportUrl={onExportUrl}
      onImportUrl={onImportUrl}
    />
  );
}

/**
 * The "Manage Passive Trees" popup of upstream `TreeTab:OpenSpecManagePopup`: the list of the
 * specs with its buttons, the tooltip of the hovered spec, and the tree import and export.
 */
function TreeSpecManager(props: TreeSpecManagerProps): JSX.Element {
  const { specs, urlTools } = props;
  const [selectedId, setSelectedId] = useState(specs.active);
  const [hovered, setHovered] = useState<number>();
  const tooltip = useSpecTooltip(props.loadTooltip, hovered, props.revision);
  let selected = specs.active;
  if (specs.sets.some((spec) => spec.id === selectedId)) {
    selected = selectedId;
  }
  return (
    <Modal title="Manage Passive Trees" onClose={props.onClose}>
      <SpecActions specs={specs} selected={selected} onSelect={setSelectedId} />
      <div className="spec-manager-body">
        <SpecList
          specs={specs}
          rows={props.rows}
          selected={selected}
          onSelect={setSelectedId}
          onHover={setHovered}
          onLeave={() => {
            setHovered(undefined);
          }}
        />
        {tooltip !== undefined && (
          <div className="spec-manager-tooltip" role="tooltip">
            <SpecTooltip tooltip={tooltip} />
          </div>
        )}
      </div>
      <div className="modal-actions">
        {renderUrlTools(urlTools)}
        <button type="button" onClick={props.onClose}>
          Done
        </button>
      </div>
    </Modal>
  );
}

export { TreeSpecManager };
export type { TreeUrlTools };
