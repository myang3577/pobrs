// Inline handlers are idiomatic React; zero-based tier index reads clearer as a literal.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */

// Props carry readonly affix group definitions.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { AffixGroupOption, AffixSource } from "../../../../../backend/types";
import { affixSlotLabel, affixSourceLabel, formatTierLabel } from "./use-affix-pool";
import type { JSX } from "react";
import { useState } from "react";

interface AffixGroupRowProps {
  readonly addDisabled?: boolean | undefined;
  readonly addLabelPrefix?: string | undefined;
  readonly disabled: boolean;
  readonly group: AffixGroupOption;
  readonly isActive?: boolean | undefined;
  readonly showTags?: boolean | undefined;
  readonly onAdd: (tierId: string, source: AffixSource) => void;
}

function resolveTierId(group: AffixGroupOption, selected: string): string {
  if (group.tiers.some((tier) => tier.id === selected)) {
    return selected;
  }
  return group.tiers[0]?.id ?? "";
}

/** One affix group with metadata badges, tier selector, and Add button. */
function AffixGroupRow({
  addDisabled = false,
  addLabelPrefix = "Add",
  disabled,
  group,
  isActive = false,
  showTags = true,
  onAdd,
}: AffixGroupRowProps): JSX.Element {
  const [selectedTier, setSelectedTier] = useState(group.tiers[0]?.id ?? "");
  const effectiveTier = resolveTierId(group, selectedTier);

  return (
    <li className="affix-group-row">
      <div className="affix-group-head">
        <span className="affix-group-label">{group.display_label}</span>
        <span className="craft-tag">{affixSlotLabel(group.affix_type)}</span>
        {group.source === "master" && (
          <span className="craft-tag craft-tag-crafted">{affixSourceLabel(group.source)}</span>
        )}
        {isActive && <span className="craft-tag affix-on-item">On item</span>}
        {showTags && group.mod_tags.length > 0 && (
          <span className="muted affix-group-tags">{group.mod_tags.join(", ")}</span>
        )}
      </div>
      <div className="affix-group-controls">
        <select
          aria-label={`Tier for ${group.display_label}`}
          value={effectiveTier}
          disabled={disabled || group.tiers.length === 0}
          onChange={(event) => {
            setSelectedTier(event.target.value);
          }}
        >
          {group.tiers.map((tier, index) => (
            <option key={tier.id} value={tier.id}>
              {formatTierLabel(tier, index)}
            </option>
          ))}
        </select>
        <button
          type="button"
          className="picker-action"
          disabled={disabled || addDisabled || effectiveTier === ""}
          aria-label={`${addLabelPrefix} ${group.display_label}`}
          onClick={() => {
            if (effectiveTier !== "") {
              onAdd(effectiveTier, group.source);
            }
          }}
        >
          Add
        </button>
      </div>
    </li>
  );
}

export { AffixGroupRow };
