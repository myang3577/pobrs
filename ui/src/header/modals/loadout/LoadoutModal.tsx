// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, LoadoutSelection } from "../../../backend/types";
import type { Dispatch, JSX, SetStateAction } from "react";
import {
  LOADOUT_KEYS,
  activeSets,
  changesAnything,
  legacyPresetStorageKey,
  pickSets,
  presetFits,
  presetStorageKey,
  reconcileDraft,
  selectionTo,
  setsOf,
  useLoadoutPresets,
} from "./loadout-presets";
import type { LoadoutKey, LoadoutPreset, LoadoutSets } from "./loadout-presets";
import { useRef, useState } from "react";
import { Modal } from "../Modal";
import { NamedLoadouts } from "./NamedLoadouts";
import { PresetList } from "./PresetList";

interface LoadoutModalProps {
  readonly build: BuildView;
  /** Switches the sets in one undoable edit. Resolves to `false` when the switch failed. */
  readonly onApply: (selection: LoadoutSelection) => Promise<boolean>;
  readonly onClose: () => void;
}

const LABELS: Readonly<Record<LoadoutKey, string>> = {
  config_set: "Config Set",
  item_set: "Item Set",
  skill_set: "Skill Set",
  tree_spec: "Tree Spec",
};

interface SetPickersProps {
  readonly build: BuildView;
  readonly draft: LoadoutSets;
  readonly disabled: boolean;
  readonly onChange: (key: LoadoutKey, id: number) => void;
}

/** One picker for each set kind. */
function renderPickers({ build, draft, disabled, onChange }: SetPickersProps): JSX.Element {
  return (
    <div className="loadout-pickers">
      {LOADOUT_KEYS.map((key) => (
        <label key={key} className="field">
          {LABELS[key]}
          <select
            aria-label={LABELS[key]}
            value={draft[key]}
            disabled={disabled}
            onChange={(event) => {
              onChange(key, Number(event.target.value));
            }}
          >
            {setsOf(build, key).map((set) => (
              <option key={set.id} value={set.id}>
                {set.title}
              </option>
            ))}
          </select>
        </label>
      ))}
    </div>
  );
}

function setsEqual(left: LoadoutSets, right: LoadoutSets): boolean {
  return LOADOUT_KEYS.every((key) => left[key] === right[key]);
}

function useReconciledDraft(
  build: BuildView,
): readonly [LoadoutSets, Dispatch<SetStateAction<LoadoutSets>>] {
  const [draftState, setDraftState] = useState<LoadoutSets>(() => activeSets(build));
  const draft = reconcileDraft(build, draftState);
  if (!setsEqual(draft, draftState)) {
    setDraftState(draft);
  }
  return [draft, setDraftState];
}

/** Tree spec, item set, skill set, and config set pickers that switch in one undoable step. */
function LoadoutModal({ build, onApply, onClose }: LoadoutModalProps): JSX.Element {
  const [draft, setDraftState] = useReconciledDraft(build);
  const [busy, setBusy] = useState(false);
  const [applyError, setApplyError] = useState("");
  // A ref blocks a second click before React renders the disabled button.
  const busyRef = useRef(false);
  const { presets, remove, save } = useLoadoutPresets(
    presetStorageKey(build),
    legacyPresetStorageKey(build),
  );

  async function commitSelection(
    cleanSets: LoadoutSets,
    selection: LoadoutSelection,
  ): Promise<void> {
    busyRef.current = true;
    setBusy(true);
    setApplyError("");
    try {
      if (await onApply(selection)) {
        setDraftState(cleanSets);
      } else {
        setApplyError("Could not apply the loadout.");
      }
    } finally {
      busyRef.current = false;
      setBusy(false);
    }
  }

  async function apply(sets: LoadoutSets): Promise<void> {
    const cleanSets = pickSets(sets);
    const selection = selectionTo(build, cleanSets);
    if (busyRef.current || !presetFits(build, cleanSets) || !changesAnything(selection)) {
      return;
    }
    await commitSelection(cleanSets, selection);
  }

  function blockedReason(preset: LoadoutPreset): string | undefined {
    if (!presetFits(build, preset)) {
      return "A set of this preset no longer exists.";
    }
    if (!changesAnything(selectionTo(build, preset))) {
      return "These sets are active.";
    }
    return undefined;
  }

  return (
    <Modal title="Loadout" onClose={onClose}>
      <NamedLoadouts
        loadouts={build.loadouts}
        busy={busy}
        blockedReason={blockedReason}
        onApply={(loadout) => {
          void apply(loadout);
        }}
      />
      {renderPickers({
        build,
        disabled: busy,
        draft,
        onChange: (key, id) => {
          setApplyError("");
          setDraftState((prev) => ({ ...reconcileDraft(build, prev), [key]: id }));
        },
      })}
      <div className="modal-actions">
        <button
          type="button"
          disabled={
            busy || !presetFits(build, draft) || !changesAnything(selectionTo(build, draft))
          }
          onClick={() => {
            void apply(draft);
          }}
        >
          Apply Loadout
        </button>
      </div>
      {applyError !== "" && (
        <p role="alert" className="banner error">
          {applyError}
        </p>
      )}
      <PresetList
        presets={presets}
        draft={draft}
        busy={busy}
        blockedReason={blockedReason}
        onApply={(preset) => {
          void apply(preset);
        }}
        onSave={save}
        onRemove={remove}
      />
    </Modal>
  );
}

export { LoadoutModal };
