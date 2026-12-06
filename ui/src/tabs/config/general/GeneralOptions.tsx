// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { ConfigValue, ConfigView } from "../../../backend/types";
import { AddConfigOptionForm } from "./AddConfigOptionForm";
import { ConfigValueEditor } from "./ConfigValueEditor";
import type { JSX } from "react";

interface GeneralOptionsProps {
  /** The general inputs that match the search query. */
  readonly inputs: readonly ConfigView[];
  /** Whether the build has general inputs, also ones that the search hides. */
  readonly hasInputs: boolean;
  readonly disabled: boolean;
  readonly onChange: (name: string, value: ConfigValue) => Promise<boolean>;
  readonly onRemove: (name: string) => Promise<boolean>;
}

/** Config inputs without a dedicated control, and the form that adds any PoB config input. */
function GeneralOptions({
  inputs,
  hasInputs,
  disabled,
  onChange,
  onRemove,
}: GeneralOptionsProps): JSX.Element {
  return (
    <>
      <h3>Other config options</h3>
      {!hasInputs && <p className="muted">No other config options set.</p>}
      <table>
        <tbody>
          {inputs.map((input) => (
            <tr key={input.name}>
              <th scope="row">{input.name}</th>
              <td>
                <ConfigValueEditor
                  key={`${input.name}:${input.value}`}
                  input={input}
                  onChange={onChange}
                />
              </td>
              <td>
                <button
                  type="button"
                  disabled={disabled}
                  aria-label={`Remove ${input.name}`}
                  onClick={() => {
                    void onRemove(input.name);
                  }}
                >
                  Remove
                </button>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      <AddConfigOptionForm disabled={disabled} onAdd={onChange} />
    </>
  );
}

export { GeneralOptions };
