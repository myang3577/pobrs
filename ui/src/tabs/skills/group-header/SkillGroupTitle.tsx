// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// The Enabled and Full DPS boxes and the main skill list give the keyboard the same actions.
/* oxlint-disable jsx-a11y/click-events-have-key-events */
/* oxlint-disable jsx-a11y/no-noninteractive-element-interactions */

// React mouse events are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { GROUP_CLICK_TIPS, handleGroupClick, handleGroupContextMenu } from "./group-clicks";
import type { GroupClickActions } from "./group-clicks";
import type { JSX } from "react";
import type { LoadGemStates } from "./SkillGroupTooltip";
import { SkillGroupTooltip } from "./SkillGroupTooltip";
import type { SkillGroupView } from "../../../backend/types";
import { useState } from "react";

/** The number of the first group. Main group numbers are 1-based. */
const FIRST_GROUP = 1;

/** A badge of the title. */
interface TitleBadge {
  readonly className: string;
  readonly label: string;
}

interface SkillGroupTitleProps {
  readonly group: SkillGroupView;
  readonly groupIndex: number;
  readonly title: string;
  readonly isMain: boolean;
  /** The Enabled or Disabled badge. */
  readonly status: TitleBadge;
  /** The PoE 2 Spirit badge. */
  readonly spirit: TitleBadge | undefined;
  /** Changes with each build edit, so the tooltip loads again. */
  readonly buildRevision: number;
  readonly loadGemStates: LoadGemStates;
  readonly onToggleGroup: (groupIndex: number) => Promise<boolean>;
  readonly onSetMain: (mainSocketGroup: number) => Promise<boolean>;
  readonly onSetFullDps: (groupIndex: number, includeInFullDps: boolean) => Promise<boolean>;
}

/**
 * The title of a skill group with its Enabled box and badges. It has the mouse shortcuts of
 * upstream, and its hover shows the socket group tooltip.
 */
function SkillGroupTitle(props: SkillGroupTitleProps): JSX.Element {
  const { group, groupIndex, title, status, spirit, onToggleGroup } = props;
  const [hovered, setHovered] = useState(false);
  const clicks: GroupClickActions = {
    setMain: () => {
      void props.onSetMain(groupIndex + FIRST_GROUP);
    },
    toggleEnabled: () => {
      void onToggleGroup(groupIndex);
    },
    toggleFullDps: () => {
      void props.onSetFullDps(groupIndex, !group.include_in_full_dps);
    },
  };
  return (
    <h3
      title={GROUP_CLICK_TIPS}
      onClick={(event) => {
        handleGroupClick(event, clicks);
      }}
      onContextMenu={(event) => {
        handleGroupContextMenu(event, clicks);
      }}
      onMouseEnter={() => {
        setHovered(true);
      }}
      onMouseLeave={() => {
        setHovered(false);
      }}
    >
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
      {props.isMain && (
        <span className="badge skill-main-badge" title="Main skill group of the build">
          Main
        </span>
      )}
      <span className={`badge ${status.className}`}>{status.label}</span>
      {spirit !== undefined && <span className={spirit.className}>{spirit.label}</span>}
      {hovered && (
        <SkillGroupTooltip
          group={group}
          groupIndex={groupIndex}
          buildRevision={props.buildRevision}
          loadGemStates={props.loadGemStates}
        />
      )}
    </h3>
  );
}

export { SkillGroupTitle };
