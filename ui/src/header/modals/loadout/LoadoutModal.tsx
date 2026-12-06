// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, LoadoutSelection } from "../../../backend/types";
import {
  LOADOUT_KEYS,
  activeSets,
  changesAnything,
  presetFits,
  presetStorageKey,
  selectionTo,
  setsOf,
  useLoadoutPresets,
} from "./loadout-presets";
import type { LoadoutKey, LoadoutPreset, LoadoutSets } from "./loadout-presets";
import { useRef, useState } from "react";
import type { JSX } from "react";
import { Modal } from "../Modal";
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

/** Tree spec, item set, skill set, and config set pickers that switch in one undoable step. */
function LoadoutModal({ build, onApply, onClose }: LoadoutModalProps): JSX.Element {
  const [draft, setDraft] = useState<LoadoutSets>(() => activeSets(build));
  const [busy, setBusy] = useState(false);
  // A ref blocks a second click before React renders the disabled button.
  const busyRef = useRef(false);
  const { presets, remove, save } = useLoadoutPresets(presetStorageKey(build));

  async function apply(sets: LoadoutSets): Promise<void> {
    const selection = selectionTo(build, sets);
    if (busyRef.current || !changesAnything(selection)) {
      return;
    }
    busyRef.current = true;
    setBusy(true);
    try {
      if (await onApply(selection)) {
        setDraft(sets);
      }
    } finally {
      busyRef.current = false;
      setBusy(false);
    }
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
      {renderPickers({
        build,
        disabled: busy,
        draft,
        onChange: (key, id) => {
          setDraft((prev) => ({ ...prev, [key]: id }));
        },
      })}
      <div className="modal-actions">
        <button
          type="button"
          disabled={busy || !changesAnything(selectionTo(build, draft))}
          onClick={() => {
            void apply(draft);
          }}
        >
          Apply Loadout
        </button>
      </div>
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
