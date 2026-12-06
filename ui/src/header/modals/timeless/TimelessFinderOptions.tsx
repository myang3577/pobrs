// React component props include function types.
/* oxlint-disable typescript/prefer-readonly-parameter-types */
/* oxlint-disable react-perf/jsx-no-new-function-as-prop, eslint/no-ternary */

import type { TimelessFinderCatalog, TimelessSocketOption } from "../../../backend/types";
import type { JSX } from "react";

interface FinderOptions {
  readonly jewelType: number;
  readonly conqueror: string;
  readonly socketId: number | undefined;
  readonly allocatedOnly: boolean;
}

function socketLabel(socket: TimelessSocketOption): string {
  const status = socket.allocated ? "allocated" : "unallocated";
  const counts = `${socket.allocated_notables_in_radius}/${socket.notables_in_radius} notables allocated`;
  return [socket.label, status, counts, socket.current_jewel].filter(Boolean).join(" · ");
}

function TimelessFinderOptions({
  catalog,
  options,
  onChange,
}: {
  readonly catalog: TimelessFinderCatalog | undefined;
  readonly options: FinderOptions;
  readonly onChange: (patch: Partial<FinderOptions>) => void;
}): JSX.Element {
  const jewel = catalog?.jewel_types.find((entry) => entry.id === options.jewelType);
  return (
    <>
      <div className="timeless-selects">
        <label>
          Jewel Type
          <select
            value={options.jewelType}
            onChange={(event) => {
              onChange({ jewelType: Number(event.currentTarget.value) });
            }}
          >
            {catalog?.jewel_types.map(({ id, name }) => (
              <option key={id} value={id}>
                {name}
              </option>
            ))}
          </select>
        </label>
        <label>
          Conqueror
          <select
            value={options.conqueror}
            onChange={(event) => {
              onChange({ conqueror: event.currentTarget.value });
            }}
          >
            {jewel?.conquerors.map(({ name, variant_text }) => (
              <option key={name} value={name}>
                {variant_text}
              </option>
            ))}
          </select>
        </label>
        <label>
          Jewel Socket
          <select
            value={options.socketId ?? ""}
            onChange={(event) => {
              onChange({ socketId: Number(event.currentTarget.value) });
            }}
          >
            {catalog?.sockets.map((socket) => (
              <option key={socket.node_id} value={socket.node_id}>
                {socketLabel(socket)}
              </option>
            ))}
          </select>
        </label>
      </div>
      <label>
        <input
          type="checkbox"
          checked={options.allocatedOnly}
          onChange={(event) => {
            onChange({ allocatedOnly: event.currentTarget.checked });
          }}
        />
        Only allocated nodes
      </label>
    </>
  );
}

export { TimelessFinderOptions };
export type { FinderOptions };
