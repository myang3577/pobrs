// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable unicorn/no-null */

import { BuildsModal } from "./builds/BuildsModal";
import type { JSX } from "react";
import { UnsavedChangesModal } from "./UnsavedChangesModal";
import type { UnsavedGuard } from "../../state/saved-builds/use-unsaved-guard";
import type { Workbench } from "../../state/use-workbench";
import { customModsScope } from "../../state/use-tab-drafts";
import { toPayload } from "../../tabs/config/custom-mods/use-live-custom-mods";
import { useState } from "react";

interface UnsavedQuestionProps {
  readonly guard: UnsavedGuard;
  readonly workbench: Workbench;
  readonly onGuardedLoad: (name: string) => void;
}

/** Makes the custom modifier draft of the Config tab part of the build, so a save has it. */
async function saveDrafts({ build, buildGeneration, drafts, edits }: Workbench): Promise<boolean> {
  const draft = build && drafts.customMods.read(customModsScope(buildGeneration, build));
  if (draft === undefined) {
    return true;
  }
  return edits.handleSetCustomModBlocks(toPayload(draft));
}

/**
 * Asks what to do with the unsaved changes while the guard holds an action. Save of a build
 * without a name opens the saved builds dialog first. A save that fails cancels the action, so the
 * user sees the error and keeps the build.
 */
function UnsavedQuestion({ guard, workbench, onGuardedLoad }: UnsavedQuestionProps): JSX.Element {
  const [busy, setBusy] = useState(false);
  // Whether the user names the build in the saved builds dialog.
  const [naming, setNaming] = useState(false);
  const name = workbench.build?.active_build_name ?? null;

  async function save(): Promise<void> {
    setBusy(true);
    const ready = await saveDrafts(workbench);
    setBusy(false);
    if (ready && name === null) {
      setNaming(true);
    } else if (ready && name !== null && (await workbench.savedBuilds.saveWithBanner(name))) {
      guard.confirm();
    } else {
      guard.cancel();
    }
  }

  if (naming) {
    return (
      <BuildsModal
        game={workbench.status?.active_game ?? "poe1"}
        savedBuilds={workbench.savedBuilds}
        canSave={workbench.build !== undefined}
        activeBuildName={name}
        hasUnsavedChanges={() => true}
        onGuardedLoad={onGuardedLoad}
        onSaved={() => {
          guard.confirm();
        }}
        onClose={() => {
          guard.cancel();
        }}
      />
    );
  }
  return (
    <UnsavedChangesModal
      activeBuildName={name}
      busy={busy}
      onSave={() => {
        void save();
      }}
      onDiscard={() => {
        guard.confirm();
      }}
      onCancel={() => {
        guard.cancel();
      }}
    />
  );
}

export { UnsavedQuestion };
