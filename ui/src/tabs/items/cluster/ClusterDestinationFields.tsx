// Inline handlers are idiomatic React; item level bounds and null socket ID match Rust payloads.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop, unicorn/no-null */

// Props carry readonly socket lists.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ClusterCrafterState } from "./use-cluster-crafter";
import type { JSX } from "react";
import type { TreeJewelSocketView } from "../../../backend/types";
import { formatSocketOption } from "./cluster-helpers";

interface ClusterDestinationFieldsProps {
  readonly crafter: ClusterCrafterState;
  readonly disabled: boolean;
  readonly jewelSockets: readonly TreeJewelSocketView[];
}

function socketSelectValue(nodeId: number | null): string {
  if (nodeId === null) {
    return "";
  }
  return String(nodeId);
}

function parseSocketSelectValue(raw: string): number | null {
  if (raw === "") {
    return null;
  }
  return Math.trunc(Number(raw));
}

/** Destination tree socket, optional custom title, and item level controls for cluster crafting. */
function ClusterDestinationFields({
  crafter,
  disabled,
  jewelSockets,
}: ClusterDestinationFieldsProps): JSX.Element {
  return (
    <div className="craft-subsection craft-row">
      <label className="field">
        Socket into
        <select
          aria-label="Socket into"
          value={socketSelectValue(crafter.equipSocketNodeId)}
          disabled={disabled}
          onChange={(event) => {
            crafter.setEquipSocketNodeId(parseSocketSelectValue(event.target.value));
          }}
        >
          <option value="">Add to Item Pool</option>
          {jewelSockets.map((socket) => (
            <option key={socket.node_id} value={String(socket.node_id)}>
              {formatSocketOption(socket)}
            </option>
          ))}
        </select>
      </label>
      <label className="field">
        Name (optional)
        <input
          type="text"
          aria-label="Cluster jewel name"
          placeholder="Crafted Cluster Jewel"
          value={crafter.name}
          disabled={disabled}
          onChange={(event) => {
            crafter.setName(event.target.value);
          }}
        />
      </label>
      <label className="field">
        Item level
        <input
          type="number"
          aria-label="Cluster item level"
          className="gem-number"
          min={1}
          max={100}
          value={crafter.itemLevel}
          disabled={disabled}
          onChange={(event) => {
            crafter.setItemLevel(event.target.valueAsNumber);
          }}
        />
      </label>
    </div>
  );
}

export { ClusterDestinationFields };
