import type { JSX } from "react";
import type { SidebarRow } from "../backend/types/calcs";

interface StatRowsProps {
  readonly rows: readonly SidebarRow[];
  /** Whether a row with a breakdown can show it. */
  readonly breakdowns: boolean;
  /** Breakdown key of the row whose breakdown is pinned. */
  readonly pinnedKey: string | undefined;
}

function dataFlag(active: boolean): "true" | undefined {
  if (active) {
    return "true";
  }
  return undefined;
}

/** The breakdown key of a row that can show its breakdown. */
function breakdownOf(row: SidebarRow, breakdowns: boolean): string | undefined {
  if (!breakdowns || row.breakdown === null) {
    return undefined;
  }
  return row.breakdown;
}

/**
 * The value of a row. Upstream underlines the value of a row with a breakdown; here it is a button,
 * so the keyboard can show and pin the breakdown too.
 */
function renderValue(row: SidebarRow, breakdown: string | undefined, pinned: boolean): JSX.Element {
  const note = row.note !== null && <span className="stat-note"> ({row.note})</span>;
  if (breakdown === undefined) {
    return (
      <>
        {row.text}
        {note}
      </>
    );
  }
  return (
    <>
      <button type="button" className="stat-select-btn" aria-pressed={pinned}>
        {row.text}
      </button>
      {note}
    </>
  );
}

/** Label and value of each stat, as upstream's stat list (`AddDisplayStatList`). */
function StatRows({ rows, breakdowns, pinnedKey }: StatRowsProps): JSX.Element {
  return (
    <dl>
      {rows.map((row) => {
        const breakdown = breakdownOf(row, breakdowns);
        const pinned = breakdown !== undefined && breakdown === pinnedKey;
        return (
          <div
            key={`${row.key}:${row.label}`}
            className="stat-row"
            data-breakdown={breakdown}
            data-selected={dataFlag(pinned)}
            data-stat={row.key}
          >
            <dt data-tone={row.color?.toLowerCase()}>{row.label}:</dt>
            <dd data-negative={dataFlag(row.negative)}>{renderValue(row, breakdown, pinned)}</dd>
            {row.skill_part !== null && <dd className="stat-skill-part">{row.skill_part}</dd>}
            {row.source !== null && <dd className="stat-skill-source">from {row.source}</dd>}
          </div>
        );
      })}
    </dl>
  );
}

export { StatRows };
