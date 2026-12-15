// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { JSX } from "react";
import type { SkillGroupView } from "../../../backend/types";

interface SkillGroupTitleProps {
  readonly group: SkillGroupView;
  readonly groupIndex: number;
  readonly title: string;
  readonly onToggleGroup: (groupIndex: number) => Promise<boolean>;
}

/** The title and Enabled toggle of the selected skill group detail header. */
function SkillGroupTitle({
  group,
  groupIndex,
  title,
  onToggleGroup,
}: SkillGroupTitleProps): JSX.Element {
  return (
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
    </h3>
  );
}

export { SkillGroupTitle };
