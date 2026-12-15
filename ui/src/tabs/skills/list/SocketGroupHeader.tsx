// Header row of the Socket Groups list: "Socket Groups:" label + New, Delete All, Delete buttons.

import type { JSX } from "react";

interface SocketGroupHeaderProps {
  readonly canEdit: boolean;
  readonly canDeleteAll: boolean;
  readonly canDeleteSelected: boolean;
  readonly onNew: () => void;
  readonly onDeleteAll: () => void;
  readonly onDelete: () => void;
}

function SocketGroupHeader({
  canEdit,
  canDeleteAll,
  canDeleteSelected,
  onNew,
  onDeleteAll,
  onDelete,
}: SocketGroupHeaderProps): JSX.Element {
  return (
    <div className="socket-groups-header">
      <span className="socket-groups-label">Socket Groups:</span>
      <div className="socket-groups-buttons">
        <button type="button" disabled={!canEdit} onClick={onNew}>
          New
        </button>
        <button type="button" disabled={!canDeleteAll} onClick={onDeleteAll}>
          Delete All
        </button>
        <button type="button" disabled={!canDeleteSelected} onClick={onDelete}>
          Delete
        </button>
      </div>
    </div>
  );
}

export { SocketGroupHeader };
