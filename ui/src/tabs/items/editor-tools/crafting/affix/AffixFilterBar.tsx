// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props carry readonly affix source arrays.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { AffixSourceFilter, AffixTypeFilter } from "./use-affix-pool";
import { affixSourceLabel, canFracture } from "./use-affix-pool";
import type { AffixSource } from "../../../../../backend/types";
import type { JSX } from "react";

const AFFIX_TYPE_OPTIONS: readonly { readonly label: string; readonly value: AffixTypeFilter }[] = [
  { label: "All", value: "" },
  { label: "Prefix", value: "prefix" },
  { label: "Suffix", value: "suffix" },
];

function isAffixTypeFilter(value: string): value is AffixTypeFilter {
  return value === "" || value === "prefix" || value === "suffix";
}

function isAffixSourceFilter(
  value: string,
  allowed: readonly AffixSource[],
): value is AffixSourceFilter {
  return value === "" || allowed.some((entry) => entry === value);
}

interface AffixFilterBarProps {
  readonly affixType: AffixTypeFilter;
  readonly availableSources: readonly AffixSource[];
  readonly disabled: boolean;
  readonly fractured: boolean;
  readonly search: string;
  readonly source: AffixSourceFilter;
  readonly onAffixTypeChange: (value: AffixTypeFilter) => void;
  readonly onFracturedChange: (value: boolean) => void;
  readonly onSearchChange: (value: string) => void;
  readonly onSourceChange: (value: AffixSourceFilter) => void;
}

/** Filter controls (Prefix/Suffix, Source, search, Fractured toggle) for `AffixPicker`. */
function AffixFilterBar({
  affixType,
  availableSources,
  disabled,
  fractured,
  search,
  source,
  onAffixTypeChange,
  onFracturedChange,
  onSearchChange,
  onSourceChange,
}: AffixFilterBarProps): JSX.Element {
  return (
    <div className="craft-row affix-filter-bar">
      <select
        aria-label="Affix type"
        value={affixType}
        disabled={disabled}
        onChange={(event) => {
          if (isAffixTypeFilter(event.target.value)) {
            onAffixTypeChange(event.target.value);
          }
        }}
      >
        {AFFIX_TYPE_OPTIONS.map((option) => (
          <option key={option.value || "all"} value={option.value}>
            {option.label}
          </option>
        ))}
      </select>
      <select
        aria-label="Affix source"
        value={source}
        disabled={disabled}
        onChange={(event) => {
          if (isAffixSourceFilter(event.target.value, availableSources)) {
            onSourceChange(event.target.value);
          }
        }}
      >
        <option value="">Affix pool</option>
        {availableSources.map((src) => (
          <option key={src} value={src}>
            {affixSourceLabel(src)}
          </option>
        ))}
      </select>
      <input
        type="search"
        aria-label="Search affixes"
        placeholder="Search affixes..."
        value={search}
        disabled={disabled}
        onChange={(event) => {
          onSearchChange(event.target.value);
        }}
      />
      {(source === "" || canFracture(source)) && (
        <label className="craft-checkbox">
          <input
            type="checkbox"
            checked={fractured}
            disabled={disabled}
            onChange={(event) => {
              onFracturedChange(event.target.checked);
            }}
          />
          Fractured
        </label>
      )}
    </div>
  );
}

export { AffixFilterBar };
