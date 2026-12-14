// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop, react-perf/jsx-no-new-array-as-prop */

// A missing stat is 0, and a stat without a sidebar row shows at scale 1.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, ComparePowerRow, TreeGraphView } from "../../../backend/types";
import type { CompareViewState } from "../compare-view-props";
import { HeaderSelect } from "../../../header/HeaderSelect";
import type { JSX } from "react";
import { POWER_STAT_OPTIONS } from "../../../tree/toolbar/power/power-stats";
import type { PowerStatFormat } from "./power-rows";
import { PowerTable } from "./PowerTable";
import type { Workbench } from "../../../state/use-workbench";
import { useComparePower } from "./use-compare-power";

interface ComparePowerReportProps {
  readonly primary: BuildView;
  readonly compared: BuildView;
  readonly index: number;
  readonly powerState: CompareViewState["power"];
  readonly tree: TreeGraphView | undefined;
  readonly compare: Workbench["compare"];
}

type Category = "config" | "items" | "skill_gems" | "support_gems" | "tree";

/** The check boxes of upstream, with their tooltips. */
const CATEGORIES: readonly (readonly [Category, string, string])[] = [
  ["tree", "Tree:", "Include passive tree nodes from compared build"],
  ["items", "Items:", "Include items from compared build"],
  ["skill_gems", "Skill gems:", "Include skill gem groups unique to compared build"],
  ["support_gems", "Support gems:", "Include support gems from compared build's active skill"],
  ["config", "Config:", "Include config option differences from compared build"],
];

const NO_METRIC = { label: "-- Select Metric --", value: "" };
const METRIC_TOOLTIP = "Select a metric to calculate power report";

/** The stats of upstream `data.powerStatList` with an output name, as the report lists them. */
function metricOptions(game: BuildView["game"]): readonly { label: string; value: string }[] {
  return POWER_STAT_OPTIONS[game].flatMap(({ label, metric }) => {
    if (metric.kind !== "stat") {
      return [];
    }
    return [{ label, value: metric.stat }];
  });
}

/** The output name of a power stat. `MinionLife` of the list is `Minion.Life` in the output. */
function outputKey(stat: string): string {
  if (stat.startsWith("Minion")) {
    return `Minion.${stat.slice("Minion".length)}`;
  }
  return stat;
}

/** The scale and direction of the stat from the sidebar row of the active build. */
function statFormat(primary: BuildView, stat: string): PowerStatFormat {
  const key = outputKey(stat);
  const sections = [...primary.sidebar.player, ...primary.sidebar.minion];
  const row = sections.flatMap((section) => section.blocks.flat()).find((each) => each.key === key);
  return {
    before: primary.stats[key] ?? 0,
    lowerIsBetter: row?.lower_is_better ?? false,
    scale: row?.scale ?? 1,
  };
}

function impactColumnLabel(
  stat: string,
  options: readonly { label: string; value: string }[],
): string {
  if (stat === "") {
    return "";
  }
  return options.find((option) => option.value === stat)?.label ?? "";
}

/** "Compare Power Report" of upstream's Summary view. */
function ComparePowerReport({
  primary,
  compared,
  index,
  powerState,
  tree,
  compare,
}: ComparePowerReportProps): JSX.Element {
  const { categories, setCategories, setSortColumn, setStat, sortColumn, stat } = powerState;
  const state = useComparePower(compare, { categories, compared, index, primary, stat });
  const options = [NO_METRIC, ...metricOptions(primary.game)];
  const statLabel = impactColumnLabel(stat, options);
  let rows: ComparePowerRow[] = [];
  if (state.status === "ready") {
    rows = [...state.report.rows];
  }
  return (
    <section className="compare-power-report" aria-label="Compare Power Report">
      <h3>Compare Power Report</h3>
      <div className="compare-bar">
        <HeaderSelect
          label="Metric:"
          ariaLabel="Power report metric"
          title={METRIC_TOOLTIP}
          value={stat}
          options={options}
          onChange={setStat}
        />
        {CATEGORIES.map(([key, label, title]) => (
          <label key={key} className="header-field" title={title}>
            {label}
            <input
              type="checkbox"
              checked={categories[key]}
              onChange={(event) => {
                setCategories({ ...categories, [key]: event.target.checked });
              }}
            />
          </label>
        ))}
      </div>
      {state.status === "error" && (
        <p role="alert" className="banner error">
          {state.message}
        </p>
      )}
      <PowerTable
        status={state.status}
        rows={rows}
        statLabel={statLabel}
        format={statFormat(primary, stat)}
        column={sortColumn}
        onSort={setSortColumn}
        compared={compared}
        tree={tree}
      />
    </section>
  );
}

export { ComparePowerReport };
