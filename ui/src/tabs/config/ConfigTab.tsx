// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, ConfigView } from "../../backend/types";
import type { BuildEdits } from "../../state/use-build-edits";
import { ConfigValueEditor } from "./ConfigValueEditor";
import type { JSX } from "react";

/** Common PoB conditions. A checkbox for each stays above the table. */
const COMMON_CONDITIONS = [
  "usePowerCharges",
  "useFrenzyCharges",
  "useEnduranceCharges",
  "conditionUsingFlask",
] as const;

interface ConfigTabProps {
  readonly build: BuildView | undefined;
  readonly edits: BuildEdits;
}

function isCommon(input: ConfigView): boolean {
  return input.kind === "bool" && COMMON_CONDITIONS.some((name) => name === input.name);
}

/** Config inputs of the active config set, with editors for boolean and number options. */
function ConfigTab({ build, edits }: ConfigTabProps): JSX.Element {
  const config = build?.config ?? [];
  const rows = config.filter((input) => !isCommon(input));
  return (
    <section aria-label="Config" className="tab-panel">
      <div className="quick-conditions" role="group" aria-label="Common conditions">
        {COMMON_CONDITIONS.map((name) => (
          <label key={name} className="check">
            <input
              type="checkbox"
              checked={config.some((input) => input.name === name && input.value === "true")}
              disabled={build === undefined}
              onChange={(event) => {
                void edits.handleSetConfig(name, { type: "bool", value: event.target.checked });
              }}
            />
            {name}
          </label>
        ))}
      </div>
      {rows.length === 0 && <p className="muted">No other config options set.</p>}
      <table>
        <tbody>
          {rows.map((input) => (
            <tr key={input.name}>
              <th scope="row">{input.name}</th>
              <td>
                <ConfigValueEditor input={input} onChange={edits.handleSetConfig} />
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}

export { ConfigTab };
