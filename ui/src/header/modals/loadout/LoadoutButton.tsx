// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// One set of a kind leaves nothing to switch to.
/* oxlint-disable eslint/no-magic-numbers */

import type { BuildView, LoadoutSelection } from "../../../backend/types";
import type { JSX } from "react";
import { LoadoutModal } from "./LoadoutModal";
import { useState } from "react";

interface LoadoutButtonProps {
  readonly build: BuildView;
  readonly onApply: (selection: LoadoutSelection) => Promise<boolean>;
}

/** Whether the build has a second tree spec, item set, skill set, or config set to switch to. */
function hasAlternatives(build: BuildView): boolean {
  return [build.tree_specs, build.item_sets, build.skill_sets, build.config_sets].some(
    (sets) => sets.length > 1,
  );
}

/** Opens the loadout switcher. Disabled when the build has one set of each kind. */
function LoadoutButton({ build, onApply }: LoadoutButtonProps): JSX.Element {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button
        type="button"
        title="Switch the tree spec and the item, skill, and config sets in one step"
        disabled={!hasAlternatives(build)}
        onClick={() => {
          setOpen(true);
        }}
      >
        Loadout
      </button>
      {open && (
        <LoadoutModal
          build={build}
          onApply={onApply}
          onClose={() => {
            setOpen(false);
          }}
        />
      )}
    </>
  );
}

export { LoadoutButton };
