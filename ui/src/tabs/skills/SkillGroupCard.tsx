// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { AddGemInput, GemView, SkillGroupView } from "../../backend/types";
import { AddGemForm } from "./AddGemForm";
import type { JSX } from "react";
import { statusBadge } from "../../status-badge";
import { withKeys } from "../with-keys";

function gemText(gem: GemView): string {
  const parts = [`Lv ${gem.level ?? "?"}`, `Q${gem.quality ?? 0}`];
  if (gem.count > 1) {
    parts.push(`×${gem.count}`);
  }
  return parts.join(" · ");
}

function groupTitle(group: SkillGroupView): string {
  return group.label ?? group.gems[0]?.name_spec ?? "Skill group";
}

interface SkillGroupCardProps {
  readonly group: SkillGroupView;
  readonly groupIndex: number;
  readonly onToggleGroup: (groupIndex: number) => Promise<boolean>;
  readonly onToggleGem: (groupIndex: number, gemIndex: number) => Promise<boolean>;
  readonly onSetFullDps: (groupIndex: number, includeInFullDps: boolean) => Promise<boolean>;
  readonly onRemoveGroup: (groupIndex: number) => Promise<boolean>;
  readonly onAddGem: (input: AddGemInput) => Promise<boolean>;
}

/** One skill group with its gems, Full DPS toggle, Delete Group, and inline Add Gem form. */
function SkillGroupCard({
  group,
  groupIndex,
  onToggleGroup,
  onToggleGem,
  onSetFullDps,
  onRemoveGroup,
  onAddGem,
}: SkillGroupCardProps): JSX.Element {
  const badge = statusBadge(group.enabled, "Enabled", "Disabled");
  const title = groupTitle(group);
  return (
    <article className={`skill-group ${badge.className}`}>
      <div className="skill-group-header">
        <h3>
          <label className="check">
            <input
              type="checkbox"
              checked={group.enabled}
              aria-label={`Enable skill group ${title}`}
              onChange={() => {
                void onToggleGroup(groupIndex);
              }}
            />{" "}
            {title}
          </label>
          <span className={`badge ${badge.className}`}>{badge.label}</span>
        </h3>
        <div className="skill-group-actions">
          <label className="check">
            <input
              type="checkbox"
              checked={group.include_in_full_dps}
              aria-label={`Include ${title} in Full DPS`}
              onChange={(event) => {
                void onSetFullDps(groupIndex, event.target.checked);
              }}
            />
            Include in Full DPS
          </label>
          <button
            type="button"
            aria-label={`Delete skill group ${title}`}
            onClick={() => {
              void onRemoveGroup(groupIndex);
            }}
          >
            Delete Group
          </button>
        </div>
      </div>
      <p className="muted">Slot: {group.slot ?? "None"}</p>
      <ul>
        {withKeys(group.gems, (gem) => gem.name_spec).map(({ key, item: gem }, gemIndex) => (
          <li key={key} className={statusBadge(gem.enabled, "", "").className}>
            <label className="check">
              <input
                type="checkbox"
                checked={gem.enabled}
                aria-label={`Enable gem ${gem.name_spec}`}
                onChange={() => {
                  void onToggleGem(groupIndex, gemIndex);
                }}
              />{" "}
              <span>{gem.name_spec}</span>
            </label>{" "}
            <span className="muted">{gemText(gem)}</span>
            {!gem.enabled && <span className="muted"> (disabled)</span>}
          </li>
        ))}
      </ul>
      <AddGemForm groupIndex={groupIndex} groupTitle={title} onAddGem={onAddGem} />
    </article>
  );
}

export { SkillGroupCard };
