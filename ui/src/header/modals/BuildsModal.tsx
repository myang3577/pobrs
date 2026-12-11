// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { useCallback, useEffect, useRef, useState } from "react";
import type { JSX } from "react";
import { Modal } from "./Modal";
import { SavedBuildDeleteButtons } from "./SavedBuildDeleteButtons";
import type { SavedBuilds } from "../../state/saved-builds/use-saved-builds";
import { errorMessage } from "../../backend/ipc";

interface BuildsModalProps {
  readonly savedBuilds: SavedBuilds;
  /** Whether a build exists to save. */
  readonly canSave: boolean;
  /** Active saved build name, or `null` for an untitled build. */
  readonly activeBuildName: string | null;
  /** Whether the active build has unsaved changes. */
  readonly isDirty: boolean;
  /** Guarded load handler when the active build has unsaved changes. */
  readonly onGuardedLoad: (name: string) => void;
  readonly onClose: () => void;
}

/** Names of the saved builds, an error message, and a runner that shows failures. */
function useSavedList(savedBuilds: SavedBuilds): {
  names: readonly string[];
  error: string;
  busy: boolean;
  setNames: (names: readonly string[]) => void;
  attempt: (action: () => Promise<void>) => Promise<void>;
} {
  const [names, setNames] = useState<readonly string[]>([]);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  // Counts the names from save and delete. A list() answer that started earlier is stale.
  const versionRef = useRef(0);
  const replaceNames = useCallback((next: readonly string[]) => {
    versionRef.current += 1;
    setNames(next);
  }, []);
  // Blocks a second action before the re-render that disables the buttons.
  const busyRef = useRef(false);
  const attempt = useCallback(async (action: () => Promise<void>): Promise<void> => {
    if (busyRef.current) {
      return;
    }
    busyRef.current = true;
    setError("");
    setBusy(true);
    try {
      await action();
    } catch (error_) {
      setError(errorMessage(error_));
    } finally {
      busyRef.current = false;
      setBusy(false);
    }
  }, []);
  const { list } = savedBuilds;
  useEffect(() => {
    let current = true;
    const version = versionRef.current;
    async function load(): Promise<void> {
      try {
        const next = await list();
        if (current && version === versionRef.current) {
          setNames(next);
        }
      } catch (error_) {
        if (current) {
          setError(errorMessage(error_));
        }
      }
    }
    void load();
    return (): void => {
      current = false;
    };
  }, [list]);
  return { attempt, busy, error, names, setNames: replaceNames };
}

/** Saves the active build by name, and loads or deletes saved builds. */
function BuildsModal({
  savedBuilds,
  canSave,
  activeBuildName,
  isDirty,
  onGuardedLoad,
  onClose,
}: BuildsModalProps): JSX.Element {
  const { names, error, busy, setNames, attempt } = useSavedList(savedBuilds);
  const [name, setName] = useState(activeBuildName ?? "");
  // The saved build whose Delete waits for confirmation.
  const [confirming, setConfirming] = useState<string>();
  const trimmed = name.trim();

  function handleSave(): void {
    setConfirming(undefined);
    void attempt(async () => {
      setNames(await savedBuilds.save(trimmed));
      setName(trimmed);
    });
  }

  function handleLoad(saved: string): void {
    setConfirming(undefined);
    if (isDirty) {
      onClose();
      onGuardedLoad(saved);
      return;
    }
    void attempt(async () => {
      await savedBuilds.load(saved);
      onClose();
    });
  }

  return (
    <Modal title="Saved builds" onClose={onClose}>
      <form
        className="builds-save"
        onSubmit={(event) => {
          event.preventDefault();
          handleSave();
        }}
      >
        <label>
          Build name
          <input
            type="text"
            value={name}
            onChange={(event) => {
              setName(event.target.value);
            }}
          />
        </label>
        <button type="submit" disabled={busy || !canSave || trimmed === ""}>
          Save
        </button>
      </form>
      {error !== "" && (
        <p role="alert" className="banner error">
          {error}
        </p>
      )}
      {names.length === 0 && <p className="muted">No saved builds.</p>}
      <ul className="builds-list" aria-label="Saved builds list">
        {names.map((saved) => (
          <li key={saved}>
            <span>{saved}</span>
            {saved === activeBuildName && <small className="muted">(active)</small>}
            <button
              type="button"
              aria-label={`Load ${saved}`}
              disabled={busy}
              onClick={() => {
                handleLoad(saved);
              }}
            >
              Load
            </button>
            <SavedBuildDeleteButtons
              name={saved}
              busy={busy}
              confirming={confirming === saved}
              onRequest={() => {
                setConfirming(saved);
              }}
              onCancel={() => {
                setConfirming(undefined);
              }}
              onConfirm={() => {
                setConfirming(undefined);
                void attempt(async () => {
                  setNames(await savedBuilds.remove(saved));
                });
              }}
            />
          </li>
        ))}
      </ul>
    </Modal>
  );
}

export { BuildsModal };
