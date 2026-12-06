// Inline handlers are idiomatic React; zero count checks read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */

// Props carry readonly cluster notable lists.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { MAX_CLUSTER_PREFIXES, MAX_CLUSTER_SUFFIXES } from "./cluster-helpers";
import { useMemo, useState } from "react";
import type { ClusterJewelNotableOption } from "../../../backend/types";
import type { JSX } from "react";
import { affixSlotLabel } from "../editor-tools/crafting/affix/use-affix-pool";

interface ClusterNotablePickerProps {
  readonly disabled: boolean;
  readonly loading: boolean;
  readonly maxNotables: number;
  readonly notables: readonly ClusterJewelNotableOption[];
  readonly prefixCount: number;
  readonly selected: readonly ClusterJewelNotableOption[];
  readonly suffixCount: number;
  readonly onRemove: (notableId: string) => void;
  readonly onToggle: (notableId: string) => void;
}

function canAddNotable(
  notable: ClusterJewelNotableOption,
  counts: {
    readonly maxNotables: number;
    readonly prefixCount: number;
    readonly selectedCount: number;
    readonly suffixCount: number;
  },
): boolean {
  if (counts.selectedCount >= counts.maxNotables) {
    return false;
  }
  if (notable.affix_type === "suffix") {
    return counts.suffixCount < MAX_CLUSTER_SUFFIXES;
  }
  return counts.prefixCount < MAX_CLUSTER_PREFIXES;
}

function optionClassName(isSelected: boolean): string {
  if (isSelected) {
    return "craft-picker-option craft-chip-active";
  }
  return "craft-picker-option";
}

function filterNotables(
  notables: readonly ClusterJewelNotableOption[],
  search: string,
): readonly ClusterJewelNotableOption[] {
  const needle = search.trim().toLowerCase();
  if (needle === "") {
    return notables;
  }
  return notables.filter(
    (entry) =>
      entry.name.toLowerCase().includes(needle) ||
      entry.mod_tags.some((tag) => tag.toLowerCase().includes(needle)),
  );
}

/** Searchable rollable notable selector enforcing cluster jewel notable and 2P/2S budgets. */
function ClusterNotablePicker({
  disabled,
  loading,
  maxNotables,
  notables,
  prefixCount,
  selected,
  suffixCount,
  onRemove,
  onToggle,
}: ClusterNotablePickerProps): JSX.Element {
  const [search, setSearch] = useState("");
  const selectedIds = useMemo(() => new Set(selected.map((entry) => entry.id)), [selected]);
  const filtered = useMemo(() => filterNotables(notables, search), [notables, search]);

  return (
    <section className="craft-subsection" aria-label="Rollable notables">
      <div className="craft-row">
        <span className="item-control-title">
          Notables ({selected.length} / {maxNotables})
        </span>
        <span className="muted" aria-label="Cluster affix budget">
          Prefixes {prefixCount} / {MAX_CLUSTER_PREFIXES} · Suffixes {suffixCount} /{" "}
          {MAX_CLUSTER_SUFFIXES}
        </span>
      </div>
      {selected.length > 0 && (
        <div className="craft-chip-grid" aria-label="Selected notables">
          {selected.map((notable) => (
            <button
              key={notable.id}
              type="button"
              className="craft-chip craft-chip-active"
              disabled={disabled}
              aria-label={`Remove notable ${notable.name}`}
              onClick={() => {
                onRemove(notable.id);
              }}
            >
              {notable.name} ×
            </button>
          ))}
        </div>
      )}
      <input
        type="search"
        aria-label="Search cluster notables"
        placeholder="Filter notables..."
        value={search}
        disabled={disabled}
        onChange={(event) => {
          setSearch(event.target.value);
        }}
      />
      {loading && <p className="muted">Loading cluster notables...</p>}
      {!loading && filtered.length === 0 && <p className="muted">No matching notables.</p>}
      {filtered.length > 0 && (
        <ul className="craft-picker-list" aria-label="Cluster jewel notables">
          {filtered.map((notable) => {
            const isSelected = selectedIds.has(notable.id);
            const allowAdd = canAddNotable(notable, {
              maxNotables,
              prefixCount,
              selectedCount: selected.length,
              suffixCount,
            });
            return (
              <li key={notable.id}>
                <button
                  type="button"
                  className={optionClassName(isSelected)}
                  aria-pressed={isSelected}
                  disabled={disabled || (!isSelected && !allowAdd)}
                  onClick={() => {
                    onToggle(notable.id);
                  }}
                >
                  <span>{notable.name}</span>{" "}
                  <span className="muted">
                    ({affixSlotLabel(notable.affix_type)} · iLvl {notable.level})
                  </span>
                </button>
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}

export { ClusterNotablePicker };
