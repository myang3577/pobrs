// Inline handlers and DOM events are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { CALC_MODE_OPTIONS, calcModeOf } from "../sections/calcs-options";
import type { CalcMode } from "../../../backend/types";
import type { CalcsOptionValues } from "../sections/calcs-options";
import type { CellInteraction } from "../sections/cell-interaction";
import type { JSX } from "react";
import { SelectRow } from "./IndexedSelectRow";
import { searchMatchAttr } from "../sections/lua-pattern";

interface EffectDetailRowsProps {
  readonly strings: Readonly<Record<string, string>>;
  readonly options: CalcsOptionValues;
  readonly hasMinion: boolean;
  readonly search: string;
  readonly cells: CellInteraction;
  readonly onChangeOptions: (options: CalcsOptionValues) => void;
}

interface EffectRowSpec {
  readonly label: string;
  readonly output: string;
  readonly modes: readonly CalcMode[];
  readonly breakdown?: string;
}

const MODE_HELP = `This controls the calculation of the stats shown in this tab.
The stats in the sidebar are always shown in Effective DPS mode, regardless of this setting.

Unbuffed: No auras, buffs, or other support skills or effects will apply. This is equivalent to standing in town.
Buffed: Aura and buff skills apply. This is equivalent to standing in your hideout with auras and buffs turned on.
In Combat: Charges and combat buffs such as Onslaught will also apply. This will show your character sheet stats in combat.
Effective DPS: Curses and enemy properties (such as resistances and status conditions) will also apply. This estimates your true DPS.`;

const EFFECT_ROWS: readonly EffectRowSpec[] = [
  {
    breakdown: "SkillBuffs",
    label: "Aura and Buff Skills",
    modes: ["buffed", "combat", "effective"],
    output: "BuffList",
  },
  { label: "Combat Buffs", modes: ["combat", "effective"], output: "CombatList" },
  {
    breakdown: "SkillDebuffs",
    label: "Curses and Debuffs",
    modes: ["effective"],
    output: "CurseList",
  },
];

function activeAttr(active: boolean): "true" | undefined {
  if (active) {
    return "true";
  }
  return undefined;
}

/** The id of the breakdown of a row. As the text, it has the prefix of the shown actor. */
function breakdownIdOf(row: EffectRowSpec, prefix: string, text: string): string | undefined {
  if (row.breakdown !== undefined && text !== "") {
    return `${prefix}${row.breakdown}`;
  }
  return undefined;
}

function renderEffectCellValue(spec: {
  readonly id: string | undefined;
  readonly label: string;
  readonly text: string;
  readonly cells: CellInteraction;
}): JSX.Element | string {
  const { cells, id, label, text } = spec;
  if (id === undefined) {
    return text;
  }
  return (
    <button
      type="button"
      className="stat-select-btn"
      aria-label={`${label}: ${text}`}
      aria-pressed={cells.pinnedCell === id}
      onMouseEnter={(event) => {
        cells.onHoverCell(id, event.currentTarget);
      }}
      onMouseLeave={() => {
        cells.onHoverCell();
      }}
      onClick={(event) => {
        cells.onClickCell(id, event.currentTarget);
      }}
    >
      {text}
    </button>
  );
}

/** Calculation Mode selector and Buff / Combat Buff / Curse effect rows of `View Skill Details`. */
function EffectDetailRows({
  strings,
  options,
  hasMinion,
  search,
  cells,
  onChangeOptions,
}: EffectDetailRowsProps): JSX.Element {
  let prefix = "";
  if (options.showMinion && hasMinion) {
    prefix = "Minion.";
  }
  const visible = EFFECT_ROWS.filter(({ modes }) => modes.includes(options.mode));

  return (
    <>
      <SelectRow
        label="Calculation Mode"
        className="calcs-select calcs-select-mode"
        options={CALC_MODE_OPTIONS}
        value={options.mode}
        disabled={false}
        title={MODE_HELP}
        search={search}
        onChange={(value) => {
          const mode = calcModeOf(value);
          if (mode !== undefined) {
            onChangeOptions({ ...options, mode });
          }
        }}
      />
      {visible.map((row) => {
        const text = strings[`${prefix}${row.output}`] ?? "";
        const id = breakdownIdOf(row, prefix, text);
        const active =
          id !== undefined &&
          (cells.pinnedCell === id || (cells.pinnedCell === undefined && cells.hoveredCell === id));
        return (
          <tr key={row.output}>
            <th scope="row" data-search-match={searchMatchAttr(row.label, search)}>
              {row.label}:
            </th>
            <td className="calcs-effect-cell" data-active={activeAttr(active)}>
              {renderEffectCellValue({ cells, id, label: row.label, text })}
            </td>
          </tr>
        );
      })}
    </>
  );
}

export { EffectDetailRows };
