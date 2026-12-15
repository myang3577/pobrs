// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  SavedTimelessFinder,
  TimelessFinderCatalog,
  TimelessSocketOption,
} from "../../../../backend/types";
import { FilterNodesRow } from "./FilterNodesRow";
import type { FinderOptions } from "./finder-options";
import { FinderRow } from "./FinderRow";
import type { JSX } from "react";

const SOCKET_JEWEL_TITLE = [
  "Double clicking a result also equips the jewel in its jewel socket.",
  "The socket must be allocated on your current tree; if it isn't, the jewel is only added to your item list.",
  "A jewel already in that socket is replaced.",
].join("\n");

function allocation(socket: TimelessSocketOption): string {
  if (socket.allocated) {
    return "allocated";
  }
  return "unallocated";
}

function socketLabel(socket: TimelessSocketOption): string {
  const status = allocation(socket);
  const counts = `${socket.allocated_notables_in_radius}/${socket.notables_in_radius} notables allocated`;
  return [socket.label, status, counts, socket.current_jewel].filter(Boolean).join(" · ");
}

interface TimelessJewelRowsProps {
  readonly catalog: TimelessFinderCatalog | undefined;
  readonly options: FinderOptions;
  readonly onChange: (patch: Partial<FinderOptions>) => void;
  readonly saved: SavedTimelessFinder;
  readonly onSave: (fields: Partial<SavedTimelessFinder>) => void;
}

/** The rows of upstream's finder from `Jewel Type:` to `Socket Jewel:`. */
function TimelessJewelRows(props: TimelessJewelRowsProps): JSX.Element {
  const { catalog, options, onChange, saved } = props;
  const jewel = catalog?.jewel_types.find((entry) => entry.id === options.jewelType);
  return (
    <>
      <FinderRow label="Jewel Type:">
        {(id) => (
          <select
            id={id}
            value={options.jewelType}
            onChange={(event) => {
              onChange({ jewelType: Number(event.currentTarget.value) });
            }}
          >
            {catalog?.jewel_types.map(({ id: type, name }) => (
              <option key={type} value={type}>
                {name}
              </option>
            ))}
          </select>
        )}
      </FinderRow>
      <FinderRow label="Conqueror:">
        {(id) => (
          <select
            id={id}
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
        )}
      </FinderRow>
      <FinderRow label="Jewel Socket:">
        {(id) => (
          <select
            id={id}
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
        )}
      </FinderRow>
      <FilterNodesRow options={options} onChange={onChange} />
      <FinderRow label="Socket Jewel:" title={SOCKET_JEWEL_TITLE}>
        {(id) => (
          <input
            id={id}
            type="checkbox"
            checked={saved.socket_allocate}
            onChange={(event) => {
              props.onSave({ socket_allocate: event.currentTarget.checked });
            }}
          />
        )}
      </FinderRow>
    </>
  );
}

export { TimelessJewelRows };
