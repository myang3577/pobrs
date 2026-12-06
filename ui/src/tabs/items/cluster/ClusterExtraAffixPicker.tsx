// Inline handlers are idiomatic React; zero count checks read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */

// Props carry readonly cluster affix group lists.

import { MAX_CLUSTER_PREFIXES, MAX_CLUSTER_SUFFIXES } from "./cluster-helpers";
import { useMemo, useState } from "react";
import type { AffixGroupOption } from "../../../backend/types";
import { AffixGroupRow } from "../editor-tools/crafting/affix/AffixGroupRow";
import type { JSX } from "react";
import type { SelectedExtraAffix } from "./cluster-helpers";

interface ClusterExtraAffixPickerProps {
  readonly disabled: boolean;
  readonly prefixCount: number;
  readonly prefixes: readonly AffixGroupOption[];
  readonly selected: readonly SelectedExtraAffix[];
  readonly suffixCount: number;
  readonly suffixes: readonly AffixGroupOption[];
  readonly onAdd: (tierId: string) => void;
  readonly onRemove: (affixId: string) => void;
}

function isGroupSlotFull(
  group: AffixGroupOption,
  prefixCount: number,
  suffixCount: number,
): boolean {
  if (group.affix_type === "suffix") {
    return suffixCount >= MAX_CLUSTER_SUFFIXES;
  }
  return prefixCount >= MAX_CLUSTER_PREFIXES;
}

/** Optional small-passive prefix and suffix picker respecting the 2P/2S cluster jewel budget. */
function ClusterExtraAffixPicker({
  disabled,
  prefixCount,
  prefixes,
  selected,
  suffixCount,
  suffixes,
  onAdd,
  onRemove,
}: ClusterExtraAffixPickerProps): JSX.Element {
  const [open, setOpen] = useState(false);
  const selectedGroups = useMemo(() => new Set(selected.map((entry) => entry.group)), [selected]);
  const allGroups = useMemo(() => [...prefixes, ...suffixes], [prefixes, suffixes]);

  return (
    <section className="craft-subsection" aria-label="Small passive affixes">
      <div className="craft-row">
        <button
          type="button"
          aria-expanded={open}
          disabled={disabled}
          onClick={() => {
            setOpen(!open);
          }}
        >
          Small-passive affixes ({selected.length})
        </button>
      </div>
      {selected.length > 0 && (
        <div className="craft-chip-grid" aria-label="Selected small passive affixes">
          {selected.map((entry) => (
            <button
              key={entry.affixId}
              type="button"
              className="craft-chip craft-chip-active"
              disabled={disabled}
              aria-label={`Remove extra affix ${entry.label}`}
              onClick={() => {
                onRemove(entry.affixId);
              }}
            >
              {entry.label} ×
            </button>
          ))}
        </div>
      )}
      {open && allGroups.length > 0 && (
        <ul className="affix-group-list" aria-label="Cluster small passive affixes">
          {allGroups.map((group) => (
            <AffixGroupRow
              key={`${group.affix_type}:${group.group}`}
              addLabelPrefix="Add extra affix"
              group={group}
              showTags={false}
              disabled={
                disabled ||
                isGroupSlotFull(group, prefixCount, suffixCount) ||
                selectedGroups.has(group.group)
              }
              onAdd={(tierId) => {
                onAdd(tierId);
              }}
            />
          ))}
        </ul>
      )}
    </section>
  );
}

export { ClusterExtraAffixPicker };
