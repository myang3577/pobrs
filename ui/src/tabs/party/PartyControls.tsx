// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { PartyEdit, PartyView } from "../../backend/types/config";
import type { JSX } from "react";

interface PartyControlsProps {
  readonly party: PartyView;
  readonly onEdit: (edit: PartyEdit) => Promise<boolean>;
}

/** The view switch and the effect buttons of the Party tab. */
function PartyControls({ party, onEdit }: PartyControlsProps): JSX.Element {
  return (
    <div className="party-controls">
      <label
        className="check"
        title={
          "This shows the advanced info like what stats each aura/curse etc are adding, as well as enables the ability to edit them without a re-export\n" +
          "Do not edit any boxes unless you know what you are doing, use copy/paste or import instead"
        }
      >
        Show Advanced Info
        <input
          type="checkbox"
          checked={party.show_advanced_tools}
          onChange={(event) => {
            void onEdit({ type: "showAdvancedTools", value: event.target.checked });
          }}
        />
      </label>
      <button
        type="button"
        title={
          "Removes the effects of the supports, without removing the data\n" +
          'Use "rebuild all" to apply the effects again'
        }
        onClick={() => {
          void onEdit({ enabled: false, type: "effects" });
        }}
      >
        Disable Party Effects
      </button>
      <button
        type="button"
        title="Reparse all the inputs in case they have been disabled or they have changed since loading the build or importing"
        onClick={() => {
          void onEdit({ enabled: true, type: "effects" });
        }}
      >
        Rebuild All
      </button>
    </div>
  );
}

export { PartyControls };
