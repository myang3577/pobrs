// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Null mirrors Rust Option<T> IPC parameters.
/* oxlint-disable unicorn/no-null */

import type { Game, SkillGroupView, UpdateSkillGroupInput } from "../../../backend/types";
import { ConfigNumberInput } from "../../config/ConfigNumberInput";
import { GroupEnabledToggle } from "./GroupEnabledToggle";
import { GroupLabelInput } from "./GroupLabelInput";
import { GroupSlotSelect } from "./GroupSlotSelect";
import type { JSX } from "react";
import { WeaponSetControls } from "./weapon-sets/WeaponSetControls";

const GROUP_COUNT_MIN = 0;
const GROUP_COUNT_MAX = 999;
/** Upstream shows `groupCount or 1`. */
const DEFAULT_GROUP_COUNT = 1;

interface SkillGroupControlsProps {
  readonly game: Game;
  readonly group: SkillGroupView;
  readonly groupIndex: number;
  readonly groupTitle: string;
  readonly onUpdateGroup: (input: UpdateSkillGroupInput) => Promise<boolean>;
  readonly onToggleGroup: (groupIndex: number) => Promise<boolean>;
  readonly onSetFullDps: (groupIndex: number, includeInFullDps: boolean) => Promise<boolean>;
}

/**
 * The label and the settings of a skill group, as the upstream detail rows: the label, then
 * `Socketed in:` (`PoE` 1) or the weapon sets (`PoE` 2), `Enabled:`, `Include in Full DPS:`, and
 * the `Count:` of a granted group.
 */
function SkillGroupControls({
  game,
  group,
  groupIndex,
  groupTitle,
  onUpdateGroup,
  onToggleGroup,
  onSetFullDps,
}: SkillGroupControlsProps): JSX.Element {
  return (
    <>
      <div className="skill-group-controls">
        <GroupLabelInput
          key={`label:${group.label ?? ""}`}
          group={group}
          groupIndex={groupIndex}
          groupTitle={groupTitle}
          onUpdateGroup={onUpdateGroup}
        />
      </div>
      <div className="skill-group-controls">
        {game === "poe1" && (
          <GroupSlotSelect
            slot={group.slot}
            groupTitle={groupTitle}
            disabled={group.source !== null}
            onChange={(slot) => {
              void onUpdateGroup({ groupIndex, slot });
            }}
          />
        )}
        {group.weapon_sets !== null && (
          <WeaponSetControls
            weaponSets={group.weapon_sets}
            groupTitle={groupTitle}
            onChange={(weaponSets) => {
              void onUpdateGroup({ groupIndex, weaponSets });
            }}
          />
        )}
        <GroupEnabledToggle
          game={game}
          enabled={group.enabled}
          groupIndex={groupIndex}
          groupTitle={groupTitle}
          onToggleGroup={onToggleGroup}
        />
        <label className="gem-field">
          Include in Full DPS:{" "}
          <input
            type="checkbox"
            checked={group.include_in_full_dps && group.enabled}
            aria-label={`Include ${groupTitle} in Full DPS`}
            onChange={(event) => {
              void onSetFullDps(groupIndex, event.target.checked);
            }}
          />
        </label>
        {group.source !== null && (
          <label className="gem-field">
            Count:{" "}
            <ConfigNumberInput
              key={`group-count:${group.group_count ?? ""}`}
              name={`Group count of ${groupTitle}`}
              className="gem-number"
              value={String(group.group_count ?? DEFAULT_GROUP_COUNT)}
              min={GROUP_COUNT_MIN}
              max={GROUP_COUNT_MAX}
              integer
              onCommit={async (next) => onUpdateGroup({ groupCount: next, groupIndex })}
              onClear={async () => onUpdateGroup({ groupCount: null, groupIndex })}
            />
          </label>
        )}
      </div>
    </>
  );
}

export { SkillGroupControls };
