// Inline handlers are idiomatic React; memoizing each button adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props and callback signatures are readonly at the interface level.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { CalcCellView, CalcRowView, CalcSectionView } from "../../../backend/types";
import type { JSX } from "react";
import { TextSpans } from "./TextSpans";
import { useState } from "react";
import { withKeys } from "../../../shared/with-keys";

/** The cell whose breakdown is open. */
interface CellSelection {
  readonly selectedCell: string | undefined;
  readonly onSelectCell: (cell: string) => void;
}

/** Keeps the collapsed state of a sub-section in the build, so that a save writes it. */
type SectionCollapse = (id: string, subsection: string, collapsed: boolean) => void;

interface CalcSectionCardProps {
  readonly section: CalcSectionView;
  readonly selection: CellSelection;
  readonly onCollapse?: SectionCollapse | undefined;
}

const ONE_COLUMN = 1;

function cellName(cell: CalcCellView): string {
  return cell.text.map((span) => span.text).join("");
}

function renderCell(cell: CalcCellView, label: string, selection: CellSelection): JSX.Element {
  const { id } = cell;
  if (id === null) {
    return <TextSpans spans={cell.text} />;
  }
  return (
    <button
      type="button"
      className="stat-select-btn"
      aria-label={`${label}: ${cellName(cell)}`}
      aria-pressed={selection.selectedCell === id}
      onClick={() => {
        selection.onSelectCell(id);
      }}
    >
      <TextSpans spans={cell.text} />
    </button>
  );
}

/** A row without a label has the headers of the columns. */
function renderHeaderRow(row: CalcRowView): JSX.Element {
  return (
    <>
      <th scope="col">
        <span className="visually-hidden">Stat</span>
      </th>
      {withKeys(row.cells, cellName).map(({ item, key }) => (
        <th key={key} scope="col">
          <TextSpans spans={item.text} />
        </th>
      ))}
    </>
  );
}

function renderRow(row: CalcRowView, selection: CellSelection): JSX.Element {
  const { label } = row;
  if (label === null) {
    return renderHeaderRow(row);
  }
  return (
    <>
      <th scope="row" data-tone={row.color?.toLowerCase()}>
        {label}
      </th>
      {withKeys(row.cells, cellName).map(({ item, key }) => (
        <td key={key}>{renderCell(item, label, selection)}</td>
      ))}
    </>
  );
}

/** A section of the Calcs tab. Each of its parts collapses. */
function CalcSectionCard({ section, selection, onCollapse }: CalcSectionCardProps): JSX.Element {
  // The collapsed state that the build has, by sub-section, after a toggle of the user.
  const [known, setKnown] = useState<Readonly<Record<string, boolean>>>({});
  return (
    <div className="calc-card calc-section" data-wide={String(section.width > ONE_COLUMN)}>
      {section.sub_sections.map((sub) => (
        <section key={sub.label} aria-label={sub.label}>
          <details
            open={!sub.collapsed}
            onToggle={(event) => {
              const collapsed = !event.currentTarget.open;
              if (collapsed !== (known[sub.id] ?? sub.collapsed)) {
                setKnown((prev) => ({ ...prev, [sub.id]: collapsed }));
                onCollapse?.(section.id, sub.id, collapsed);
              }
            }}
          >
            <summary>
              <h3 className="stat-group-title">{sub.label}</h3>{" "}
              <span className="calc-extra">
                <TextSpans spans={sub.extra} />
              </span>
            </summary>
            <table className="calc-table">
              <tbody>
                {withKeys(sub.rows, (row) => row.label ?? "").map(({ item, key }) => (
                  <tr key={key}>{renderRow(item, selection)}</tr>
                ))}
              </tbody>
            </table>
          </details>
        </section>
      ))}
    </div>
  );
}

export { CalcSectionCard };
export type { CellSelection, SectionCollapse };
