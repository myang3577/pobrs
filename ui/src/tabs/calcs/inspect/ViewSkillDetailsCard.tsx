// Inline handlers and IPC props are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type {
  BuildView,
  CalcsSkillTarget,
  MonsterLibrary,
  SkillChoices,
  SkillChoicesUpdate,
} from "../../../backend/types";
import type { CellInteraction, SectionCollapse } from "../sections/cell-interaction";
import type { CalcsOptionValues } from "../sections/calcs-options";
import type { CalcsSkillChoicesInput } from "../../../backend/types/calcs";
import { EffectDetailRows } from "./EffectDetailRows";
import type { JSX } from "react";
import type { LoadGemStates } from "../../skills/group-header/SkillGroupTooltip";
import { MinionDetailRows } from "./MinionDetailRows";
import { SkillSelectRows } from "./SkillSelectRows";
import { searchMatchAttr } from "../sections/lua-pattern";

interface ViewSkillDetailsCardProps {
  readonly build: BuildView;
  readonly buildRevision: number;
  readonly groupIndex: number;
  readonly choices: SkillChoices | null | undefined;
  readonly options: CalcsOptionValues;
  readonly hasMinion: boolean;
  readonly strings: Readonly<Record<string, string>>;
  readonly search: string;
  readonly collapsed: boolean;
  readonly cells: CellInteraction;
  readonly loadGemStates?: LoadGemStates | undefined;
  readonly onSelectGroup: (target: CalcsSkillTarget) => void;
  readonly onUpdateChoices: (input: CalcsSkillChoicesInput) => Promise<boolean>;
  readonly onChangeOptions: (options: CalcsOptionValues) => void;
  readonly onCollapse: SectionCollapse;
  readonly onOpenLibrary?: ((library: MonsterLibrary) => void) | undefined;
}

function collapseAriaLabel(collapsed: boolean): string {
  if (collapsed) {
    return "Expand View Skill Details";
  }
  return "Collapse View Skill Details";
}

function collapseGlyph(collapsed: boolean): string {
  if (collapsed) {
    return "+";
  }
  return "-";
}

function minionChoicesOf(
  hasGroup: boolean,
  choices: SkillChoices | null | undefined,
): SkillChoices["minion"] | undefined {
  if (hasGroup) {
    return choices?.minion;
  }
  return undefined;
}

/**
 * Upstream `View Skill Details` 3-column collapsible section at the top of group 1
 * (`CalcsTab.lua:44-148`, PoE 2 `:45-188`).
 */
function ViewSkillDetailsCard(props: ViewSkillDetailsCardProps): JSX.Element {
  const {
    build,
    buildRevision,
    groupIndex,
    choices,
    options,
    hasMinion,
    strings,
    search,
    collapsed,
    cells,
    loadGemStates,
    onSelectGroup,
    onUpdateChoices,
    onChangeOptions,
    onCollapse,
    onOpenLibrary,
  } = props;
  const group = build.skills[groupIndex];

  async function handleChoiceUpdate(update: SkillChoicesUpdate): Promise<boolean> {
    return onUpdateChoices({ choices: update, groupIndex });
  }

  const minionChoices = minionChoicesOf(group !== undefined, choices);

  return (
    <section
      aria-label="View Skill Details"
      className="calc-card calc-section calcs-skill-details"
      data-wide="true"
    >
      <div className="calc-section-header">
        <h3
          className="stat-group-title"
          data-search-match={searchMatchAttr("View Skill Details", search)}
        >
          View Skill Details:
        </h3>
        <div className="calc-section-actions">
          <button
            type="button"
            className="calc-toggle-btn"
            aria-label={collapseAriaLabel(collapsed)}
            aria-expanded={!collapsed}
            onClick={() => {
              onCollapse("SkillSelect", "ViewSkillDetails", !collapsed);
            }}
          >
            {collapseGlyph(collapsed)}
          </button>
        </div>
      </div>
      {!collapsed && (
        <table className="calc-table calcs-skill-details-table">
          <colgroup>
            <col className="calc-label-col" />
            <col />
          </colgroup>
          <tbody>
            <SkillSelectRows
              build={build}
              buildRevision={buildRevision}
              groupIndex={groupIndex}
              choices={choices}
              search={search}
              loadGemStates={loadGemStates}
              onSelectGroup={onSelectGroup}
              onUpdateChoices={onUpdateChoices}
              onChoiceUpdate={handleChoiceUpdate}
            />
            <MinionDetailRows
              game={build.game}
              hasMinion={hasMinion}
              showMinion={options.showMinion}
              minion={minionChoices}
              search={search}
              onShowMinionChange={(showMinion) => {
                onChangeOptions({ ...options, showMinion });
              }}
              onChangeChoice={handleChoiceUpdate}
              onOpenLibrary={onOpenLibrary}
            />
            <EffectDetailRows
              strings={strings}
              options={options}
              hasMinion={hasMinion}
              search={search}
              cells={cells}
              onChangeOptions={onChangeOptions}
            />
          </tbody>
        </table>
      )}
    </section>
  );
}

export { ViewSkillDetailsCard };
export type { ViewSkillDetailsCardProps };
