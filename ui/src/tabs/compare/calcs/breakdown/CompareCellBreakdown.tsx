// Props are readonly at the interface level.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// The groups of modifiers are small local components of the panel.
/* oxlint-disable react/no-multi-comp */

import type { BreakdownEntry, CellBreakdown, CellBreakdownPart } from "../../../../backend/types";
import { MOD_TYPE_LABEL, formatEntryValue } from "../../../calcs/breakdown-format";
import { BreakdownText } from "../../../calcs/sections/breakdown/BreakdownText";
import type { CommonMod } from "./mod-groups";
import type { JSX } from "react";
import { groupMods } from "./mod-groups";
import { withKeys } from "../../../../shared/with-keys";

interface CompareCellBreakdownProps {
  readonly label: string;
  readonly primaryLabel: string;
  readonly comparedLabel: string;
  /** Breakdown of the cell in each build. `undefined` while it loads or when it has none. */
  readonly primary: CellBreakdown | undefined;
  readonly compared: CellBreakdown | undefined;
}

const NONE = 0;
const NO_PARTS: readonly CellBreakdownPart[] = [];
const NO_MODS: readonly BreakdownEntry[] = [];

function entryValue(entry: BreakdownEntry): string {
  return formatEntryValue(entry.mod_type, entry.value);
}

function entryKey(entry: BreakdownEntry): string {
  return `${entry.source}|${entry.mod_name}|${entry.mod_type}|${entry.value}`;
}

/** A modifier with its value as the panel shows it. */
interface ModRowData {
  readonly key: string;
  readonly entry: BreakdownEntry;
  readonly value: string;
}

function ModRow({ entry, value }: Omit<ModRowData, "key">): JSX.Element {
  return (
    <tr>
      <td>{value}</td>
      <td>
        <span className="breakdown-badge" data-mod-type={entry.mod_type}>
          {MOD_TYPE_LABEL[entry.mod_type]}
        </span>
      </td>
      <td>{entry.mod_name}</td>
      <td className="breakdown-source">{entry.source}</td>
    </tr>
  );
}

/** The value of a common modifier: one value, or the value of each build when they differ. */
function commonValue({ compared, primary }: CommonMod): string {
  const [own, other] = [entryValue(primary), entryValue(compared)];
  if (own === other) {
    return own;
  }
  return `${own} / ${other}`;
}

function ModGroup({
  title,
  rows,
}: {
  readonly title: string;
  readonly rows: readonly {
    readonly key: string;
    readonly entry: BreakdownEntry;
    readonly value: string;
  }[];
}): JSX.Element | undefined {
  if (rows.length === NONE) {
    return undefined;
  }
  return (
    <div className="breakdown-group">
      <h4>{title}</h4>
      <table className="breakdown-table">
        <tbody>
          {rows.map((row) => (
            <ModRow key={row.key} entry={row.entry} value={row.value} />
          ))}
        </tbody>
      </table>
    </div>
  );
}

function commonRows(common: readonly CommonMod[]): readonly ModRowData[] {
  return common.map((mod) => ({ entry: mod.primary, key: mod.key, value: commonValue(mod) }));
}

function onlyRows(
  entries: readonly BreakdownEntry[],
): { key: string; entry: BreakdownEntry; value: string }[] {
  return withKeys(entries, entryKey).map(({ item, key }) => ({
    entry: item,
    key,
    value: entryValue(item),
  }));
}

/** The modifiers of a part of both builds: common, then of each build only. */
function PartMods({
  primary,
  compared,
  primaryLabel,
  comparedLabel,
}: {
  readonly primary: readonly BreakdownEntry[];
  readonly compared: readonly BreakdownEntry[];
  readonly primaryLabel: string;
  readonly comparedLabel: string;
}): JSX.Element {
  const groups = groupMods(primary, compared);
  return (
    <>
      <ModGroup title="Common" rows={commonRows(groups.common)} />
      <ModGroup title={`${primaryLabel} only`} rows={onlyRows(groups.primaryOnly)} />
      <ModGroup title={`${comparedLabel} only`} rows={onlyRows(groups.comparedOnly)} />
    </>
  );
}

/** The labels of the parts of both breakdowns, in the order of the active build. */
function partLabels(
  primary: CellBreakdown | undefined,
  compared: CellBreakdown | undefined,
): readonly (string | null)[] {
  const parts = [...(primary?.parts ?? NO_PARTS), ...(compared?.parts ?? NO_PARTS)];
  return [...new Set(parts.map((part) => part.label))];
}

function partOf(
  breakdown: CellBreakdown | undefined,
  label: string | null,
): CellBreakdownPart | undefined {
  return breakdown?.parts.find((part) => part.label === label);
}

/**
 * The breakdown of a hovered row for both builds (`CompareCalcsHelpers.DrawCalcsTooltip`): the
 * breakdown lines of each build, and the modifiers that both builds or one build have.
 */
function CompareCellBreakdown(props: CompareCellBreakdownProps): JSX.Element {
  const { compared, comparedLabel, primary, primaryLabel } = props;
  return (
    <section aria-label="Stat Breakdown" className="stat-breakdown-panel compare-calcs-tooltip">
      <div className="breakdown-header">
        <h3>{props.label}</h3>
      </div>
      {partLabels(primary, compared).map((label) => {
        const own = partOf(primary, label);
        const other = partOf(compared, label);
        return (
          <div key={label ?? ""}>
            {own?.breakdown !== undefined && (
              <div className="breakdown-group">
                <h4>{primaryLabel}:</h4>
                <BreakdownText breakdown={own.breakdown} />
              </div>
            )}
            {other?.breakdown !== undefined && (
              <div className="breakdown-group">
                <h4>{comparedLabel}:</h4>
                <BreakdownText breakdown={other.breakdown} />
              </div>
            )}
            {label !== null && <h4>{label}:</h4>}
            <PartMods
              primary={own?.mods ?? NO_MODS}
              compared={other?.mods ?? NO_MODS}
              primaryLabel={primaryLabel}
              comparedLabel={comparedLabel}
            />
          </div>
        );
      })}
    </section>
  );
}

export { CompareCellBreakdown };
