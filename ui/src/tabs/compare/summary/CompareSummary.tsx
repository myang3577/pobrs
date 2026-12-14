import { ComparePowerReport } from "./ComparePowerReport";
import type { CompareViewProps } from "../compare-view-props";
import type { JSX } from "react";
import { summaryBlocks } from "./summary-rows";

const FIRST = 0;

/** The stats of both builds and the compare power report (`CompareTab:DrawSummary`). */
function CompareSummary(props: CompareViewProps): JSX.Element {
  const { compared, comparedLabel, index, primary, primaryLabel, viewState, workbench } = props;
  const blocks = summaryBlocks(primary, compared);
  return (
    <div className="compare-summary">
      <table className="compare-stats" aria-label="Compared stats">
        <thead>
          <tr>
            <th scope="col">Stat</th>
            <th scope="col" className="compare-primary">
              {primaryLabel}
            </th>
            <th scope="col" className="compare-other">
              {comparedLabel}
            </th>
            <th scope="col">Difference</th>
          </tr>
        </thead>
        {blocks.map((block) => (
          <tbody key={block[FIRST]?.key}>
            {block.map((row) => (
              <tr key={row.key}>
                <th scope="row" data-tone={row.color?.toLowerCase()}>
                  {row.label}
                </th>
                <td>{row.primaryText}</td>
                <td className="compare-other">{row.comparedText}</td>
                <td className={row.delta?.direction}>{row.delta?.text ?? ""}</td>
              </tr>
            ))}
          </tbody>
        ))}
      </table>
      <ComparePowerReport
        primary={primary}
        compared={compared}
        index={index}
        powerState={viewState.power}
        tree={workbench.tree}
        compare={workbench.compare}
      />
    </div>
  );
}

export { CompareSummary };
