// Inline form handlers do not need memoization.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop, eslint/no-ternary */

import "./timeless.css";

import type { JSX } from "react";
import { Modal } from "../Modal";
import { TimelessFallback } from "./fallback/TimelessFallback";
import { TimelessFilters } from "./TimelessFilters";
import type { TimelessFinderActions } from "./TimelessFinderButton";
import { TimelessFinderOptions } from "./TimelessFinderOptions";
import type { TimelessModOption } from "../../../backend/types";
import { TimelessResults } from "./TimelessResults";
import { useTimelessOptions } from "./use-timeless-options";
import { useTimelessSearch } from "./use-timeless-search";

const NO_MODS: readonly TimelessModOption[] = [];

function TimelessFinderModal({
  actions,
  onClose,
}: {
  readonly actions: TimelessFinderActions;
  readonly onClose: () => void;
}): JSX.Element {
  const selection = useTimelessOptions(actions.timelessFinderCatalog, actions);
  const operation = useTimelessSearch(actions, onClose);
  const { catalog, conqueror, filters, jewel, options, request, socket } = selection;
  const alert = selection.error ?? operation.error;
  const showFilters = !selection.pending && selection.error === undefined;
  return (
    <Modal title="Timeless Jewel Seed Finder" onClose={onClose}>
      {alert !== undefined && (
        <p role="alert" className="banner error">
          {alert}
        </p>
      )}
      {selection.pending && <p role="status">Loading jewel catalog…</p>}
      {conqueror?.lut_available === false && (
        <p role="status">Lookup table missing for {jewel?.name}.</p>
      )}
      <fieldset className="timeless-form" disabled={operation.pending !== undefined}>
        <TimelessFinderOptions
          catalog={catalog}
          options={options}
          saved={selection.saved}
          onChange={(patch) => {
            selection.setOptions(patch);
            operation.clear();
          }}
          onSave={(fields) => {
            selection.save(fields);
          }}
        />
        {showFilters && (
          <TimelessFilters
            key={options.jewelType}
            filters={filters}
            mods={catalog?.searchable_mods ?? NO_MODS}
            jewelType={options.jewelType}
            onChange={(next) => {
              selection.setFilters(next);
              operation.clear();
            }}
          />
        )}
        {showFilters && (
          <TimelessFallback
            fallback={selection.fallback}
            jewelType={options.jewelType}
            load={actions.timelessFallbackWeights}
            mode={selection.saved.fallback_weight_mode}
            mods={catalog?.searchable_mods ?? NO_MODS}
            onChange={(jewelType, next) => {
              selection.setFallback(jewelType, next);
              operation.clear();
            }}
            onMode={(mode) => {
              selection.save({ fallback_weight_mode: mode });
            }}
          />
        )}
        <div>
          <button
            type="button"
            disabled={request === undefined}
            onClick={() => {
              if (request !== undefined) {
                operation.search(request);
              }
            }}
          >
            {operation.pending === "search" ? "Searching…" : "Search Seeds"}
          </button>
        </div>
        {operation.result !== undefined &&
          request !== undefined &&
          socket !== undefined &&
          conqueror !== undefined && (
            <TimelessResults
              result={operation.result}
              socketWarning={selection.saved.socket_allocate && !socket.allocated}
              onApply={(seed) => {
                operation.apply({
                  conqueror: conqueror.name,
                  jewel_type: request.jewel_type,
                  seed,
                  socket_jewel: selection.saved.socket_allocate,
                  socket_node_id: socket.node_id,
                });
              }}
            />
          )}
      </fieldset>
    </Modal>
  );
}

export { TimelessFinderModal };
