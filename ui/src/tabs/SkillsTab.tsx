// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildEdits } from "../state/use-build-edits";
import type { BuildView } from "../backend/types";
import type { JSX } from "react";
import { SkillGroupCard } from "./SkillGroupCard";
import { withKeys } from "./with-keys";

interface SkillsTabProps {
  readonly build: BuildView | undefined;
  readonly edits: BuildEdits;
}

/** Skill groups of the active skill set. Checkboxes enable or disable groups and gems. */
function SkillsTab({ build, edits }: SkillsTabProps): JSX.Element {
  const groups = build?.skills ?? [];
  return (
    <section aria-label="Skills" className="tab-panel">
      {groups.length === 0 && <p className="muted">No skills.</p>}
      {withKeys(groups, (group) => group.slot ?? "none").map(({ key, item }, groupIndex) => (
        <SkillGroupCard
          key={key}
          group={item}
          groupIndex={groupIndex}
          onToggleGroup={edits.handleToggleGroup}
          onToggleGem={edits.handleToggleGem}
        />
      ))}
    </section>
  );
}

export { SkillsTab };
