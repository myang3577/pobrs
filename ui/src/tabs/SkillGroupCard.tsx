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

/** One skill group with its gems. Read-only. */
function SkillGroupCard({ group }: { readonly group: SkillGroupView }): JSX.Element {
  const badge = statusBadge(group.enabled, "Enabled", "Disabled");
  return (
    <article className={`skill-group ${badge.className}`}>
      <h3>
        {groupTitle(group)}
        <span className={`badge ${badge.className}`}>{badge.label}</span>
      </h3>
      <p className="muted">Slot: {group.slot ?? "None"}</p>
      <ul>
        {withKeys(group.gems, (gem) => gem.name_spec).map(({ key, item: gem }) => (
          <li key={key} className={statusBadge(gem.enabled, "", "").className}>
            <span>{gem.name_spec}</span> <span className="muted">{gemText(gem)}</span>
            {!gem.enabled && <span className="muted"> (disabled)</span>}
          </li>
        ))}
      </ul>
    </article>
  );
}

export { SkillGroupCard };
