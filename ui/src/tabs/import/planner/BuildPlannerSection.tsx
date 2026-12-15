// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { AUTHOR_PLACEHOLDER, NAME_PLACEHOLDER, useBuildPlanner } from "./use-build-planner";
import type { BuildPlannerCommands } from "../../../backend/types/build-files";
import type { BuildPlannerDraft } from "./use-build-planner";
import type { BuildView } from "../../../backend/types";
import type { DraftSlot } from "../../../state/use-tab-drafts";
import type { JSX } from "react";
import { PlannerMessage } from "./PlannerMessage";
import { PlannerPathControls } from "./PlannerPathControls";
import { PlannerSets } from "./PlannerSets";

interface BuildPlannerSectionProps {
  readonly build: BuildView;
  readonly commands: BuildPlannerCommands;
  /** Where the controls stay when the workspace unmounts the tab. */
  readonly draftSlot: DraftSlot<BuildPlannerDraft>;
  /** The build generation that the kept controls belong to. */
  readonly draftScope: string;
  /** Sets whether an item slot without a note gets generated item text. The build keeps it. */
  readonly onSetGeneratedItemText: (on: boolean) => Promise<boolean>;
}

/** Export of a `PoE` 2 build to the build planner of the game (upstream `ImportTab.lua`). */
function BuildPlannerSection({
  build,
  commands,
  draftSlot,
  draftScope,
  onSetGeneratedItemText,
}: BuildPlannerSectionProps): JSX.Element {
  const planner = useBuildPlanner(commands, build, { scope: draftScope, slot: draftSlot });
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
      <label
        className="check"
        title="For items without a note, generate a note that contains the current mods, item name and item base"
      >
        <input
          type="checkbox"
          checked={build.build_planner.generated_item_text}
          onChange={(event) => {
            void onSetGeneratedItemText(event.target.checked);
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
          onClose={() => {
            planner.clearMessage();
          }}
        />
      )}
    </section>
  );
}

export { BuildPlannerSection };
