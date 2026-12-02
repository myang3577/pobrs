// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { GemView, SkillGroupView } from "../backend/types";
import type { JSX } from "react";
import { statusBadge } from "../status-badge";
import { withKeys } from "./with-keys";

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
  readonly onToggleGroup: (groupIndex: number) => Promise<void>;
  readonly onToggleGem: (groupIndex: number, gemIndex: number) => Promise<void>;
}

/** One skill group with its gems. A checkbox enables or disables the group or a gem. */
function SkillGroupCard({
  group,
  groupIndex,
  onToggleGroup,
  onToggleGem,
}: SkillGroupCardProps): JSX.Element {
  const badge = statusBadge(group.enabled, "Enabled", "Disabled");
  return (
    <article className={`skill-group ${badge.className}`}>
      <h3>
        <label className="check">
          <input
            type="checkbox"
            checked={group.enabled}
            aria-label={`Enable skill group ${groupTitle(group)}`}
            onChange={() => {
              void onToggleGroup(groupIndex);
            }}
          />{" "}
          {groupTitle(group)}
        </label>
        <span className={`badge ${badge.className}`}>{badge.label}</span>
      </h3>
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
    </article>
  );
}

export { SkillGroupCard };
