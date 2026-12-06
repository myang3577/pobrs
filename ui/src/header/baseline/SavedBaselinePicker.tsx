// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { useEffect, useState } from "react";
import type { BaselineComparison } from "../../state/use-baseline-comparison";
import { GAME_LABELS } from "../../game-labels";
import type { Game } from "../../backend/types";
import type { JSX } from "react";
import type { SavedBuilds } from "../../state/use-saved-builds";
import { baselineLabel } from "../../state/use-baseline-comparison";
import { errorMessage } from "../../backend/ipc";

interface SavedBaselinePickerProps {
  readonly game: Game;
  readonly savedBuilds: SavedBuilds;
  readonly comparison: BaselineComparison;
}

interface PickerError {
  readonly game: Game;
  readonly message: string;
}

function activeErrorMessage(state: PickerError | undefined, game: Game): string {
  if (state !== undefined && state.game === game) {
    return state.message;
  }
  return "";
}

/** Dropdown that evaluates any saved build and pins it as the stat comparison baseline. */
function SavedBaselinePicker({
  game,
  savedBuilds,
  comparison,
}: SavedBaselinePickerProps): JSX.Element {
  const [names, setNames] = useState<readonly string[]>([]);
  const [busy, setBusy] = useState(false);
  const [errorState, setErrorState] = useState<PickerError>();
  const { list, version } = savedBuilds;

  useEffect(() => {
    let current = true;
    async function loadNames(): Promise<void> {
      try {
        const next = await list();
        if (current) {
          setNames(next);
        }
      } catch {
        // Listing failures surface when the user opens Saved builds.
      }
    }
    void loadNames();
    return (): void => {
      current = false;
    };
  }, [list, version]);

  const error = activeErrorMessage(errorState, game);

  async function pickSaved(name: string): Promise<void> {
    setErrorState(undefined);
    setBusy(true);
    try {
      const view = await savedBuilds.evaluate(name);
      if (view.game !== game) {
        setErrorState({
          game,
          message: `${name} is a ${GAME_LABELS[view.game]} build. Switch game to compare.`,
        });
        return;
      }
      comparison.pinBuild(view, `Saved: ${name} · ${baselineLabel(view)}`);
    } catch (error_) {
      setErrorState({ game, message: errorMessage(error_) });
    } finally {
      setBusy(false);
    }
  }

  return (
    <span className="baseline-picker">
      <select
        aria-label="Compare against saved build"
        value=""
        disabled={busy || names.length === 0}
        onChange={(event) => {
          const selected = event.target.value;
          if (selected !== "") {
            void pickSaved(selected);
          }
        }}
      >
        <option value="">Compare saved…</option>
        {names.map((name) => (
          <option key={name} value={name}>
            {name}
          </option>
        ))}
      </select>
      {error !== "" && (
        <span role="alert" className="banner error baseline-error">
          {error}
        </span>
      )}
    </span>
  );
}

export { SavedBaselinePicker };
