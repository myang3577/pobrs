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
      <label title="Shows the text of each box, and lets you edit it">
        <input
          type="checkbox"
          checked={party.show_advanced_tools}
          onChange={(event) => {
            void onEdit({ type: "showAdvancedTools", value: event.target.checked });
          }}
        />
        Show Advanced Info
      </label>
      <button
        type="button"
        title="Removes the effects of the party members and keeps the text"
        disabled={!party.effects_enabled}
        onClick={() => {
          void onEdit({ enabled: false, type: "effects" });
        }}
      >
        Disable Party Effects
      </button>
      <button
        type="button"
        title="Applies the effects of the boxes again"
        onClick={() => {
          void onEdit({ enabled: true, type: "effects" });
        }}
      >
        Rebuild All
      </button>
      {!party.effects_enabled && <p className="muted">The party effects are off.</p>}
    </div>
  );
}

export { PartyControls };
