// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { AUTHOR_PLACEHOLDER, NAME_PLACEHOLDER, useBuildPlanner } from "./use-build-planner";
import type { BuildPlannerCommands } from "../../../backend/types/build-files";
import type { BuildView } from "../../../backend/types";
import type { JSX } from "react";
import { PlannerMessage } from "./PlannerMessage";
import { PlannerPathControls } from "./PlannerPathControls";
import { PlannerSets } from "./PlannerSets";

interface BuildPlannerSectionProps {
  readonly build: BuildView;
  readonly commands: BuildPlannerCommands;
}

/** Export of a `PoE` 2 build to the build planner of the game (upstream `ImportTab.lua`). */
function BuildPlannerSection({ build, commands }: BuildPlannerSectionProps): JSX.Element {
  const planner = useBuildPlanner(commands, build);
  const { form, update, path, message } = planner;
  const cannotExport = path.path === "";
  return (
    <section aria-label="Export to in-game build planner">
      <h2>Export to in-game build planner</h2>
      <p>Save this build as a .build file the in-game build planner can load.</p>
      <p className="muted">Each file holds one passive tree, one skill set and one item set.</p>
      <div className="import-actions">
        <label>
          Build name
          <input
            type="text"
            placeholder={NAME_PLACEHOLDER}
            value={form.name}
            onChange={(event) => {
              update({ name: event.target.value });
            }}
          />
        </label>
        <label>
          Author name
          <input
            type="text"
            placeholder={AUTHOR_PLACEHOLDER}
            value={form.author}
            onChange={(event) => {
              update({ author: event.target.value });
            }}
          />
        </label>
      </div>
      <PlannerSets build={build} planner={planner} />
      <label title="For items without a note, generate a note that contains the current mods, item name and item base">
        <input
          type="checkbox"
          checked={form.generatedItemText}
          onChange={(event) => {
            update({ generatedItemText: event.target.checked });
          }}
        />
        Generated text for empty item notes
      </label>
      <label>
        Description:
        <textarea
          rows={4}
          value={form.description}
          onChange={(event) => {
            update({ description: event.target.value });
          }}
        />
      </label>
      <PlannerPathControls planner={planner} />
      <div className="import-actions">
        <button
          type="button"
          disabled={cannotExport}
          title="Writes a single file containing the three sets picked above."
          onClick={() => {
            void planner.exportSelected();
          }}
        >
          Export Selected Sets
        </button>
        <button
          type="button"
          disabled={cannotExport}
          title="Exports one file per loadout. The loadout name is appended to each filename."
          onClick={() => {
            void planner.exportLoadouts();
          }}
        >
          Export All Loadouts
        </button>
      </div>
      {message !== undefined && (
        <PlannerMessage
          message={message}
          onCancel={() => {
            planner.clearMessage();
          }}
        />
      )}
    </section>
  );
}

export { BuildPlannerSection };
