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

/** Check boxes that enable the skills of a Vaal gem. */
function VaalSkillToggles({ skills, onUpdate }: VaalSkillTogglesProps): JSX.Element {
  return (
    <>
      {skills.map(({ enabled, name }, index) => (
        <label key={name} className="check">
          <input
            type="checkbox"
            checked={enabled}
            aria-label={`Enable ${name}`}
            onChange={() => {
              void onUpdate(skillUpdate(index, !enabled));
            }}
          />{" "}
          {name}
        </label>
      ))}
    </>
  );
}

export { VaalSkillToggles };
