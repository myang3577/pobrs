// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ConfigValue, ConfigView } from "../../backend/types";
import type { JSX } from "react";
import { TOGGLE_GROUPS } from "./config-controls";

interface CombatTogglesProps {
  readonly config: readonly ConfigView[];
  readonly disabled: boolean;
  readonly onChange: (name: string, value: ConfigValue) => Promise<boolean>;
}

/** Checkboxes of the common combat conditions, in groups. */
function CombatToggles({ config, disabled, onChange }: CombatTogglesProps): JSX.Element {
  return (
    <div className="combat-toggles">
      {TOGGLE_GROUPS.map((group) => (
        <fieldset key={group.title} className="config-group" disabled={disabled}>
          <legend>{group.title}</legend>
          {group.toggles.map(({ label, name }) => (
            <label key={name} className="check">
              <input
                type="checkbox"
                checked={config.some((input) => input.name === name && input.value === "true")}
                onChange={(event) => {
                  void onChange(name, { type: "bool", value: event.target.checked });
                }}
              />
              {label}
            </label>
          ))}
        </fieldset>
      ))}
    </div>
  );
}

export { CombatToggles };
