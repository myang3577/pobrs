import type { BuildView, NamedSetSummary } from "../../../../backend/types";
import { BuildSetSelector } from "../../../sets/BuildSetSelector";
import type { ItemsTabProps } from "../../layout/items-tab-props";
import type { JSX } from "react";
import { TreeSocketRow } from "./TreeSocketRow";
import type { TreeSpecHandlers } from "../../../../tree/overlay/tools/TreeSpecBar";
import { TreeSpecManager } from "../../../../tree/toolbar/specs/TreeSpecManager";
import type { TreeUrlTools } from "../../../../tree/toolbar/specs/TreeSpecManager";
import { itemsTabSockets } from "./tree-sockets";
import { setOperations } from "../../../sets/set-edits";
import { useSpecManager } from "../../../../tree/toolbar/specs/use-spec-manager";

interface PassiveTreeSlotsProps {
  readonly build: BuildView;
  readonly tab: ItemsTabProps;
  readonly onOpenItem: (itemId: number) => void;
}

const SINGLE_SPEC = 1;
const FIRST_SOCKET = 1;

function specHandlers(build: BuildView, edits: ItemsTabProps["edits"]): TreeSpecHandlers {
  const ops = setOperations(edits);
  return {
    active: build.active_spec,
    handleCreate: ops.onCreate,
    handleDelete: ops.onDelete,
    handleDuplicate: ops.onDuplicate,
    handleMove: ops.onMove,
    handleRename: ops.onRename,
    handleSelect: edits.handleSetActiveSpec,
    sets: build.tree_specs,
  };
}

function urlTools({ buildRevision, edits, treeTools }: ItemsTabProps): TreeUrlTools {
  return {
    buildRevision,
    handleExportUrl: treeTools.exportActiveTreeUrl,
    handleImportUrl: edits.handleImportTreeUrl,
  };
}

function socketedItems(build: BuildView): ReadonlySet<number> {
  return new Set(build.jewel_sockets.flatMap((socket) => socket.item_id ?? []));
}

function hasOneSpec(sets: readonly NamedSetSummary[]): boolean {
  return sets.length <= SINGLE_SPEC;
}

/**
 * Upstream's "Passive tree:" drop-down with "Manage...", and a "Socket #N:" row for each allocated
 * jewel socket of the base tree, in node ID order.
 */
function PassiveTreeSlots({ build, tab, onOpenItem }: PassiveTreeSlotsProps): JSX.Element {
  const { edits, treeTools } = tab;
  const specs = specHandlers(build, edits);
  const manager = useSpecManager(specs, treeTools.listTreeSpecRows, String(tab.buildRevision));
  const socketed = socketedItems(build);
  return (
    <section className="items-tree-slots" aria-label="Passive tree sockets">
      <BuildSetSelector
        label="Passive tree:"
        active={specs.active}
        disabled={hasOneSpec(specs.sets)}
        sets={specs.sets}
        onSelect={specs.handleSelect}
        onManage={manager.handleOpen}
      />
      {itemsTabSockets(build.jewel_sockets).map((socket, index) => (
        <TreeSocketRow
          key={socket.node_id}
          build={build}
          socket={socket}
          index={index + FIRST_SOCKET}
          socketed={socketed}
          treeTools={treeTools}
          onSetJewel={edits.handleSetTreeJewel}
          onOpenItem={onOpenItem}
        />
      ))}
      {manager.open && (
        <TreeSpecManager
          specs={specs}
          rows={manager.rows}
          urlTools={urlTools(tab)}
          onClose={manager.handleClose}
        />
      )}
    </section>
  );
}

export { PassiveTreeSlots };
