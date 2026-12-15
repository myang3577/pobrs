// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { JSX } from "react";
import type { VaalSkill } from "../../../backend/types/gems";

/** Which skills of a Vaal gem are enabled. */
interface VaalSkillUpdate {
  readonly enableGlobal1?: boolean;
  readonly enableGlobal2?: boolean;
}

interface VaalSkillTogglesProps {
  readonly skills: readonly VaalSkill[];
  readonly onUpdate: (update: VaalSkillUpdate) => Promise<boolean>;
}

const FIRST = 0;

function skillUpdate(index: number, enabled: boolean): VaalSkillUpdate {
  if (index === FIRST) {
    return { enableGlobal1: enabled };
  }
  return { enableGlobal2: enabled };
}

/** `Enable <skill>:` check boxes of the skills of a Vaal gem (`enableGlobal1`, `enableGlobal2`). */
function VaalSkillToggles({ skills, onUpdate }: VaalSkillTogglesProps): JSX.Element {
  return (
    <span className="skill-group-controls">
      {skills.map(({ enabled, name }, index) => (
        <label key={name} className="gem-field">
          Enable {name}:{" "}
          <input
            type="checkbox"
            checked={enabled}
            aria-label={`Enable ${name}`}
            onChange={() => {
              void onUpdate(skillUpdate(index, !enabled));
            }}
          />
        </label>
      ))}
    </span>
  );
}

export { VaalSkillToggles };
