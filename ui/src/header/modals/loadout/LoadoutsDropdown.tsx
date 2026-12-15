// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Zero-based index lookup reads clearer with -1.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, NamedLoadout } from "../../../backend/types";
import type { BuildEdits } from "../../../state/edits/use-build-edits";
import type { JSX } from "react";
import { LoadoutsHelpModal } from "./LoadoutsHelpModal";
import { ManageLoadoutsModal } from "./ManageLoadoutsModal";
import { useState } from "react";

const HEADER_VALUE = "__loadouts__";
const SEPARATOR_VALUE = "__separator__";
const MANAGE_VALUE = "__manage__";
const SYNC_VALUE = "__sync__";
const HELP_VALUE = "__help__";

type OpenPopup = "help" | "manage" | undefined;

interface LoadoutsDropdownProps {
  readonly build: BuildView;
  readonly edits: Pick<BuildEdits, "handleEditLoadout" | "handleSwitchLoadout">;
}

function activeLoadoutValue(build: BuildView): string {
  const index = build.loadouts.findIndex(
    (loadout: NamedLoadout) =>
      loadout.tree_spec === build.active_spec &&
      loadout.item_set === build.active_item_set &&
      loadout.skill_set === build.active_skill_set &&
      loadout.config_set === build.active_config_set,
  );
  if (index !== -1) {
    return String(index);
  }
  return HEADER_VALUE;
}

function popupForAction(value: string): OpenPopup {
  if (value === MANAGE_VALUE) {
    return "manage";
  }
  if (value === HELP_VALUE) {
    return "help";
  }
  return undefined;
}

/**
 * Top-bar Loadouts dropdown matching upstream `Build.lua:309-332` and `SyncLoadouts`:
 * `Loadouts:`, named loadouts, `-----`, `Manage`, `Sync`, `Help >>`.
 */
function LoadoutsDropdown({ build, edits }: LoadoutsDropdownProps): JSX.Element {
  const [popup, setPopup] = useState<OpenPopup>();

  function handleChange(value: string): void {
    const nextPopup = popupForAction(value);
    if (nextPopup !== undefined) {
      setPopup(nextPopup);
      return;
    }
    const loadout = build.loadouts[Number(value)];
    if (loadout !== undefined) {
      void edits.handleSwitchLoadout({
        config_set: loadout.config_set,
        item_set: loadout.item_set,
        skill_set: loadout.skill_set,
        tree_spec: loadout.tree_spec,
      });
    }
  }

  return (
    <>
      <select
        aria-label="Loadouts"
        className="loadouts-select"
        value={activeLoadoutValue(build)}
        onChange={(event) => {
          handleChange(event.target.value);
        }}
      >
        <option value={HEADER_VALUE}>Loadouts:</option>
        {build.loadouts.map((loadout, index) => (
          <option key={loadout.name} value={String(index)}>
            {loadout.name}
          </option>
        ))}
        <option value={SEPARATOR_VALUE} disabled>
          -----
        </option>
        <option value={MANAGE_VALUE}>Manage</option>
        <option value={SYNC_VALUE}>Sync</option>
        <option value={HELP_VALUE}>Help &gt;&gt;</option>
      </select>
      {popup === "manage" && (
        <ManageLoadoutsModal
          build={build}
          edits={edits}
          onClose={() => {
            setPopup(undefined);
          }}
        />
      )}
      {popup === "help" && (
        <LoadoutsHelpModal
          onClose={() => {
            setPopup(undefined);
          }}
        />
      )}
    </>
  );
}

export { LoadoutsDropdown };
