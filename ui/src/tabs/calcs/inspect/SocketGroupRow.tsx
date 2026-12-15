// Inline handlers and DOM events are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Empty group count checks read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { BuildView, CalcsSkillTarget } from "../../../backend/types";
import type { JSX } from "react";
import type { LoadGemStates } from "../../skills/group-header/SkillGroupTooltip";
import { SkillGroupTooltip } from "../../skills/group-header/SkillGroupTooltip";
import { searchMatchAttr } from "../sections/lua-pattern";
import { socketGroupRowLabel } from "./socket-group-label";
import { useState } from "react";
import { withKeys } from "../../../shared/with-keys";

interface SocketGroupRowProps {
  /** Label of the row. `undefined` shows the Calcs tab label, which names the PoE 2 weapon sets. */
  readonly label?: string | undefined;
  readonly build: BuildView;
  readonly buildRevision: number;
  readonly groupIndex: number;
  readonly search: string;
  readonly loadGemStates?: LoadGemStates | undefined;
  readonly onSelectGroup: (target: CalcsSkillTarget) => void;
}

/** Socket Group selector row with hover tooltip inside `View Skill Details`. */
function SocketGroupRow({
  label,
  build,
  buildRevision,
  groupIndex,
  search,
  loadGemStates,
  onSelectGroup,
}: SocketGroupRowProps): JSX.Element {
  const [groupHover, setGroupHover] = useState(false);
  const group = build.skills[groupIndex];
  const hasGroups = build.skills.length > 0;
  const groupLabel = label ?? socketGroupRowLabel(build.game, group, build.weapon_set_count);
  let selectValue = "";
  if (hasGroups) {
    selectValue = String(groupIndex);
  }
  return (
    <tr>
      <th scope="row" data-search-match={searchMatchAttr(groupLabel, search)}>
        {groupLabel}:
      </th>
      <td>
        <div
          className="calcs-group-select-wrap"
          onMouseEnter={() => {
            setGroupHover(true);
          }}
          onMouseLeave={() => {
            setGroupHover(false);
          }}
        >
          <select
            aria-label="Socket Group"
            className="calcs-select calcs-select-wide"
            disabled={!hasGroups}
            value={selectValue}
            onChange={(event) => {
              onSelectGroup({ group_index: Number(event.target.value) });
            }}
          >
            {!hasGroups && <option value="">{"<No skills added yet>"}</option>}
            {withKeys(build.skills, (skillGroup) => skillGroup.display_label).map(
              ({ item, key }, index) => (
                <option key={key} value={String(index)}>
                  {item.display_label}
                </option>
              ),
            )}
          </select>
          {groupHover && group !== undefined && loadGemStates !== undefined && (
            <div className="calcs-group-tooltip-anchor">
              <SkillGroupTooltip
                group={group}
                groupIndex={groupIndex}
                buildRevision={buildRevision}
                loadGemStates={loadGemStates}
              />
            </div>
          )}
        </div>
      </td>
    </tr>
  );
}

export { SocketGroupRow };
